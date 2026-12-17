// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Display quantities for simulator statistics and timelines.

use std::collections::HashMap;

use quent_dynamic_attributes::DynamicAttribute;
use quent_query_engine_ui::OperatorStatistic;
use quent_ui::quantity::QuantitySpec;

pub(super) const BYTES: &str = "bytes";

// Dynamic attributes let operators report new statistics without changing
// the schema. The trade-off is that they carry no units, so we must keep
// this list in sync with the byte counts the simulator emits.
const BYTE_STATISTICS: &[&str] = &[
    "bytes_read",
    "compressed_bytes",
    "decompressed_bytes",
    "input_bytes",
    "network_bytes_sent",
    "output_bytes",
];

pub(crate) fn specs() -> HashMap<String, QuantitySpec> {
    [
        (BYTES.into(), QuantitySpec::bytes()),
        ("unit".into(), QuantitySpec::unit()),
    ]
    .into()
}

pub(crate) fn operator_statistic(attribute: &DynamicAttribute) -> OperatorStatistic {
    OperatorStatistic {
        value: attribute.clone(),
        quantity: BYTE_STATISTICS
            .contains(&attribute.key.as_str())
            .then(|| BYTES.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_byte_statistics_get_a_quantity() {
        for name in ["bytes_read", "compressed_bytes", "decompressed_bytes"] {
            let statistic = operator_statistic(&DynamicAttribute::u64(name, 42));
            assert_eq!(statistic.quantity.as_deref(), Some("bytes"));
        }

        let custom = DynamicAttribute::u64("custom_bytes", 42);
        assert_eq!(operator_statistic(&custom).quantity, None);
    }
}
