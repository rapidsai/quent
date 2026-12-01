// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Write as _,
    io::Cursor,
    sync::Arc,
};

use arrow_array::{ArrayRef, Float64Array, RecordBatch, StringArray};
use arrow_ipc::writer::StreamWriter;
use arrow_schema::{DataType, Field, Schema};
use quent_analyzer::{AnalyzerError, AnalyzerResult};
use quent_dynamic_attributes::{DynamicAttribute, DynamicValue};
use quent_query_engine_ui::{Operator, QueryBundle};

const WORKER: &str = "Worker";
const PLAN: &str = "Plan";
const PLAN_ID: &str = "Plan ID";
const OPERATOR_ID: &str = "Operator ID";
const LOGICAL_OPERATOR_TYPE: &str = "Logical Operator Type";
const LOGICAL_OPERATOR_INSTANCE: &str = "Logical Operator Instance";
const PHYSICAL_OPERATOR_TYPE: &str = "Physical Operator Type";
const PHYSICAL_OPERATOR_INSTANCE: &str = "Physical Operator Instance";
const DURATION_SECONDS: &str = "Duration (s)";
const ATTRIBUTE_PREFIX: &str = "Attribute: ";
const STATISTIC_PREFIX: &str = "Statistic: ";
const PATH_SEPARATOR: &str = " › ";

const BUILTIN_COLUMNS: [&str; 9] = [
    WORKER,
    PLAN,
    PLAN_ID,
    OPERATOR_ID,
    LOGICAL_OPERATOR_TYPE,
    LOGICAL_OPERATOR_INSTANCE,
    PHYSICAL_OPERATOR_TYPE,
    PHYSICAL_OPERATOR_INSTANCE,
    DURATION_SECONDS,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColumnKind {
    Number,
    String,
}

#[derive(Debug)]
enum CellValue {
    Number(f64),
    String(String),
}

#[derive(Debug)]
struct OperatorRow {
    worker: Option<String>,
    plan: String,
    plan_id: String,
    operator_id: String,
    logical_operator_type: Option<String>,
    logical_operator_instance: Option<String>,
    physical_operator_type: Option<String>,
    physical_operator_instance: Option<String>,
    duration_seconds: Option<f64>,
    dynamic: HashMap<String, CellValue>,
}

/// Encode one query's operators as an Arrow IPC stream for Perspective.
pub fn encode_operator_table(bundle: QueryBundle) -> AnalyzerResult<Vec<u8>> {
    encode_rows(operator_rows(&bundle))
}

fn operator_rows(bundle: &QueryBundle) -> Vec<OperatorRow> {
    let entities = &bundle.entities;
    let logical_plan_ids = entities
        .plans
        .values()
        .filter_map(|plan| plan.parent)
        .collect::<HashSet<_>>();
    let logical_operator_ids = entities
        .operators
        .values()
        .flat_map(|operator| operator.parent_operator_ids.iter().copied())
        .collect::<HashSet<_>>();
    let mut plans = entities.plans.values().collect::<Vec<_>>();
    plans.sort_by(|left, right| {
        left.worker_id
            .cmp(&right.worker_id)
            .then_with(|| left.id.cmp(&right.id))
    });

    let mut rows = Vec::new();
    for plan in plans {
        let worker = plan.worker_id.map(|id| {
            entities
                .workers
                .get(&id)
                .and_then(|worker| worker.instance_name.clone())
                .unwrap_or_else(|| id.to_string())
        });
        let plan_name = plan
            .instance_name
            .clone()
            .unwrap_or_else(|| plan.id.to_string());
        let mut operators = entities
            .operators
            .values()
            .filter(|operator| operator.plan_id == Some(plan.id))
            .collect::<Vec<_>>();
        operators.sort_by(|left, right| {
            left.operator_type_name
                .cmp(&right.operator_type_name)
                .then_with(|| left.instance_name.cmp(&right.instance_name))
                .then_with(|| left.id.cmp(&right.id))
        });

        for operator in operators {
            let parents = operator
                .parent_operator_ids
                .iter()
                .filter_map(|id| entities.operators.get(id))
                .collect::<Vec<_>>();
            let has_logical_parent = !parents.is_empty();
            let is_logical =
                logical_plan_ids.contains(&plan.id) || logical_operator_ids.contains(&operator.id);
            rows.push(OperatorRow {
                worker: worker.clone(),
                plan: plan_name.clone(),
                plan_id: plan.id.to_string(),
                operator_id: operator.id.to_string(),
                logical_operator_type: if has_logical_parent {
                    dedup_joined(
                        parents
                            .iter()
                            .filter_map(|op| op.operator_type_name.clone()),
                    )
                } else if is_logical {
                    operator.operator_type_name.clone()
                } else {
                    None
                },
                logical_operator_instance: if has_logical_parent {
                    joined(parents.iter().map(|op| operator_name(op)))
                } else if is_logical {
                    Some(operator_name(operator))
                } else {
                    None
                },
                physical_operator_type: if !is_logical || has_logical_parent {
                    operator.operator_type_name.clone()
                } else {
                    None
                },
                physical_operator_instance: if !is_logical || has_logical_parent {
                    Some(operator_name(operator))
                } else {
                    None
                },
                duration_seconds: operator.active_span.map(|span| span.duration()),
                dynamic: dynamic_cells(operator),
            });
        }
    }
    rows
}

fn joined(values: impl Iterator<Item = String>) -> Option<String> {
    let values = values.collect::<Vec<_>>();
    (!values.is_empty()).then(|| values.join(", "))
}

fn dedup_joined(values: impl Iterator<Item = String>) -> Option<String> {
    let mut seen = HashSet::new();
    let unique = values
        .filter(|value| seen.insert(value.clone()))
        .collect::<Vec<_>>();
    (!unique.is_empty()).then(|| unique.join(", "))
}

fn operator_name(operator: &Operator) -> String {
    operator
        .instance_name
        .clone()
        .unwrap_or_else(|| operator.id.to_string())
}

fn dynamic_cells(operator: &Operator) -> HashMap<String, CellValue> {
    let mut values = HashMap::new();
    let mut path = Vec::new();
    insert_attributes(
        &mut values,
        ATTRIBUTE_PREFIX,
        false,
        &mut path,
        &operator.custom_attributes,
    );
    if let Some(statistics) = &operator.statistics {
        let attributes = statistics
            .custom_statistics
            .iter()
            .map(|statistic| &statistic.value);
        insert_attributes(&mut values, "", true, &mut path, attributes);
    }
    values
}

fn insert_attributes<'a>(
    values: &mut HashMap<String, CellValue>,
    prefix: &str,
    disambiguate_reserved: bool,
    path: &mut Vec<String>,
    attributes: impl IntoIterator<Item = &'a DynamicAttribute>,
) {
    let mut occurrences = HashMap::<&'a str, usize>::new();
    for attribute in attributes {
        let occurrence = *occurrences
            .entry(attribute.key.as_str())
            .and_modify(|count| *count += 1)
            .or_insert(0);
        let Some(value) = attribute.value.as_ref() else {
            continue;
        };
        path.push(format_path_segment(&attribute.key, occurrence));
        match value {
            DynamicValue::Struct(fields) => {
                insert_attributes(values, prefix, disambiguate_reserved, path, &fields.0);
            }
            DynamicValue::List(_) => {}
            scalar => {
                let raw_name = format!("{prefix}{}", path.join(PATH_SEPARATOR));
                let column_name = if disambiguate_reserved && is_reserved_statistic_name(&raw_name)
                {
                    format!("{STATISTIC_PREFIX}{raw_name}")
                } else {
                    raw_name
                };
                if let Some(cell) = scalar_cell_value(scalar) {
                    values.insert(column_name, cell);
                }
            }
        }
        path.pop();
    }
}

fn is_reserved_statistic_name(name: &str) -> bool {
    BUILTIN_COLUMNS.contains(&name)
        || name.starts_with(ATTRIBUTE_PREFIX)
        || name.starts_with(STATISTIC_PREFIX)
}

fn format_path_segment(name: &str, occurrence: usize) -> String {
    let needs_quotes = name.is_empty()
        || name
            .chars()
            .any(|ch| matches!(ch, '›' | '[' | ']' | '"' | '\\' | '\n' | '\r'));
    let label = if needs_quotes {
        json_quote_str(name)
    } else {
        name.to_owned()
    };
    if occurrence == 0 {
        label
    } else {
        format!("{label} [{}]", occurrence + 1)
    }
}

fn json_quote_str(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for ch in value.chars() {
        match ch {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\u{0008}' => quoted.push_str("\\b"),
            '\u{000c}' => quoted.push_str("\\f"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(quoted, "\\u{:04x}", c as u32);
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

fn scalar_cell_value(value: &DynamicValue) -> Option<CellValue> {
    match value {
        DynamicValue::U8(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::U16(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::U32(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::U64(value) => Some(CellValue::Number(*value as f64)),
        DynamicValue::I8(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::I16(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::I32(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::I64(value) => Some(CellValue::Number(*value as f64)),
        DynamicValue::F32(value) => Some(CellValue::Number(f64::from(*value))),
        DynamicValue::F64(value) => Some(CellValue::Number(*value)),
        DynamicValue::String(value) => Some(CellValue::String(value.clone())),
        DynamicValue::Struct(_) | DynamicValue::List(_) => None,
    }
}

fn encode_rows(rows: Vec<OperatorRow>) -> AnalyzerResult<Vec<u8>> {
    let mut dynamic_kinds = BTreeMap::new();
    for row in &rows {
        for (name, value) in &row.dynamic {
            let kind = match value {
                CellValue::Number(_) => ColumnKind::Number,
                CellValue::String(_) => ColumnKind::String,
            };
            dynamic_kinds
                .entry(name.clone())
                .and_modify(|existing| {
                    if *existing != kind {
                        *existing = ColumnKind::String;
                    }
                })
                .or_insert(kind);
        }
    }

    let mut fields = vec![
        Field::new(WORKER, DataType::Utf8, true),
        Field::new(PLAN, DataType::Utf8, false),
        Field::new(PLAN_ID, DataType::Utf8, false),
        Field::new(OPERATOR_ID, DataType::Utf8, false),
        Field::new(LOGICAL_OPERATOR_TYPE, DataType::Utf8, true),
        Field::new(LOGICAL_OPERATOR_INSTANCE, DataType::Utf8, true),
        Field::new(PHYSICAL_OPERATOR_TYPE, DataType::Utf8, true),
        Field::new(PHYSICAL_OPERATOR_INSTANCE, DataType::Utf8, true),
        Field::new(DURATION_SECONDS, DataType::Float64, true),
    ];
    fields.extend(dynamic_kinds.iter().map(|(name, kind)| {
        Field::new(
            name,
            match kind {
                ColumnKind::Number => DataType::Float64,
                ColumnKind::String => DataType::Utf8,
            },
            true,
        )
    }));
    let schema = Arc::new(Schema::new(fields));

    let mut columns: Vec<ArrayRef> = vec![
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.worker.as_deref())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|row| row.plan.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.plan_id.as_str())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.operator_id.as_str())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.logical_operator_type.as_deref())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.logical_operator_instance.as_deref())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.physical_operator_type.as_deref())
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter()
                .map(|row| row.physical_operator_instance.as_deref())
                .collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter()
                .map(|row| row.duration_seconds)
                .collect::<Vec<_>>(),
        )),
    ];
    for (name, kind) in &dynamic_kinds {
        match kind {
            ColumnKind::Number => columns.push(Arc::new(Float64Array::from(
                rows.iter()
                    .map(|row| match row.dynamic.get(name) {
                        Some(CellValue::Number(value)) => Some(*value),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ))),
            ColumnKind::String => columns.push(Arc::new(StringArray::from(
                rows.iter()
                    .map(|row| match row.dynamic.get(name) {
                        Some(CellValue::String(value)) => Some(value.clone()),
                        Some(CellValue::Number(value)) => Some(value.to_string()),
                        None => None,
                    })
                    .collect::<Vec<_>>(),
            ))),
        }
    }

    let batch = RecordBatch::try_new(schema.clone(), columns)
        .map_err(|error| AnalyzerError::Validation(error.to_string()))?;
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = StreamWriter::try_new(&mut bytes, &schema)
        .map_err(|error| AnalyzerError::Validation(error.to_string()))?;
    writer
        .write(&batch)
        .and_then(|_| writer.finish())
        .map_err(|error| AnalyzerError::Validation(error.to_string()))?;
    drop(writer);
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use arrow_array::{Float64Array, StringArray};
    use arrow_ipc::reader::StreamReader;
    use quent_dynamic_attributes::{DynamicList, DynamicStruct};
    use quent_query_engine_ui::{OperatorStatistic, OperatorStatistics};
    use uuid::Uuid;

    use super::*;

    fn attr(key: &str, value: DynamicValue) -> DynamicAttribute {
        DynamicAttribute {
            key: key.into(),
            value: Some(value),
        }
    }

    fn stat(key: &str, value: DynamicValue) -> OperatorStatistic {
        OperatorStatistic {
            value: attr(key, value),
            quantity: None,
        }
    }

    fn dyn_struct(fields: Vec<DynamicAttribute>) -> DynamicValue {
        DynamicValue::Struct(DynamicStruct(fields))
    }

    #[test]
    fn encodes_dynamic_categories_and_measures() {
        let bytes = encode_rows(vec![OperatorRow {
            worker: Some("worker-0".into()),
            plan: "plan-0".into(),
            plan_id: "plan-id".into(),
            operator_id: "operator-id".into(),
            logical_operator_type: Some("Scan".into()),
            logical_operator_instance: Some("logical-scan".into()),
            physical_operator_type: Some("TableScan".into()),
            physical_operator_instance: Some("physical-scan".into()),
            duration_seconds: Some(1.5),
            dynamic: HashMap::from([
                (
                    "Attribute: format".into(),
                    CellValue::String("parquet".into()),
                ),
                ("rows".into(), CellValue::Number(42.0)),
            ]),
        }])
        .unwrap();

        let batch = StreamReader::try_new(Cursor::new(bytes), None)
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(
            batch
                .column_by_name(LOGICAL_OPERATOR_TYPE)
                .unwrap()
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "Scan"
        );
        assert_eq!(
            batch
                .column_by_name("Attribute: format")
                .unwrap()
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "parquet"
        );
        assert_eq!(
            batch
                .column_by_name("rows")
                .unwrap()
                .as_any()
                .downcast_ref::<Float64Array>()
                .unwrap()
                .value(0),
            42.0
        );
    }

    #[test]
    fn flattens_nested_structs_disambiguates_duplicates_and_omits_lists() {
        let operator = Operator {
            id: Uuid::nil(),
            plan_id: None,
            parent_operator_ids: Vec::new(),
            instance_name: Some("Scan".into()),
            operator_type_name: Some("Scan".into()),
            custom_attributes: vec![attr(
                "meta",
                dyn_struct(vec![attr("engine", DynamicValue::String("gpu".into()))]),
            )],
            statistics: Some(OperatorStatistics {
                custom_statistics: vec![
                    stat(
                        "Execution profile",
                        dyn_struct(vec![attr(
                            "Data volume",
                            dyn_struct(vec![attr(
                                "Input",
                                dyn_struct(vec![attr("batches", DynamicValue::U64(5))]),
                            )]),
                        )]),
                    ),
                    stat(
                        "device",
                        dyn_struct(vec![
                            attr("name", DynamicValue::String("GPU".into())),
                            attr("count", DynamicValue::U32(0)),
                            attr("count", DynamicValue::U32(3)),
                            attr(
                                "details",
                                dyn_struct(vec![attr("bytes", DynamicValue::U64(2048))]),
                            ),
                        ]),
                    ),
                    stat(
                        "devices",
                        DynamicValue::List(DynamicList::String(vec!["GPU".into()])),
                    ),
                    stat("rows", DynamicValue::U64(0)),
                    stat("rows", DynamicValue::U64(7)),
                    stat("Plan", DynamicValue::U64(99)),
                    stat("a › b", DynamicValue::U64(11)),
                ],
            }),
            active_span: None,
        };

        let dynamic = dynamic_cells(&operator);
        assert!(matches!(
            dynamic.get("Attribute: meta › engine"),
            Some(CellValue::String(value)) if value == "gpu"
        ));
        assert!(matches!(
            dynamic.get("Execution profile › Data volume › Input › batches"),
            Some(CellValue::Number(value)) if *value == 5.0
        ));
        assert!(matches!(
            dynamic.get("device › name"),
            Some(CellValue::String(value)) if value == "GPU"
        ));
        assert!(matches!(
            dynamic.get("device › count"),
            Some(CellValue::Number(value)) if *value == 0.0
        ));
        assert!(matches!(
            dynamic.get("device › count [2]"),
            Some(CellValue::Number(value)) if *value == 3.0
        ));
        assert!(matches!(
            dynamic.get("device › details › bytes"),
            Some(CellValue::Number(value)) if *value == 2048.0
        ));
        assert!(matches!(
            dynamic.get("rows"),
            Some(CellValue::Number(value)) if *value == 0.0
        ));
        assert!(matches!(
            dynamic.get("rows [2]"),
            Some(CellValue::Number(value)) if *value == 7.0
        ));
        assert!(matches!(
            dynamic.get("Statistic: Plan"),
            Some(CellValue::Number(value)) if *value == 99.0
        ));
        assert!(matches!(
            dynamic.get("\"a › b\""),
            Some(CellValue::Number(value)) if *value == 11.0
        ));
        assert!(!dynamic.contains_key("Execution profile"));
        assert!(!dynamic.contains_key("device"));
        assert!(!dynamic.contains_key("devices"));
    }
}
