// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

import type { PropsWithChildren } from 'react';
import { renderHook } from '@testing-library/react';
import { Provider, createStore } from 'jotai';
import { describe, expect, it } from 'vite-plus/test';
import type { Operator } from '@quent/utils';
import { operatorRuleAtom, ruleSelectedNodeIdsAtom } from '../atoms/operatorRule';
import { EMPTY_OPERATOR_RULE, STAT_CONDITION_MODE, type OperatorRule } from '../dag/operatorRule';
import { LONG_ENTITY_DENSITY_DEFAULT } from '../atoms/timeline';
import { useSerializableViewState } from './useSerializableViewState';

const operators = [
  { id: 'op-a', operator_type_name: 'Scan', instance_name: 'scan a' },
  { id: 'op-b', operator_type_name: 'Scan', instance_name: 'scan b' },
] as unknown as Operator[];

const rule: OperatorRule = {
  ...EMPTY_OPERATOR_RULE,
  typeNames: ['Scan'],
  statConditions: [{ field: 'rows', mode: STAT_CONDITION_MODE.TOP_N, value: 1 }],
};

function setup() {
  const store = createStore();
  const wrapper = ({ children }: PropsWithChildren) => (
    <Provider store={store}>{children}</Provider>
  );
  const { result } = renderHook(
    () =>
      useSerializableViewState({
        operatorTablePersistKey: 'test',
        operatorTableGroupKeys: [],
        operators,
      }),
    { wrapper }
  );
  return { store, view: result.current };
}

describe('useSerializableViewState selection rule', () => {
  it('captures no rule fields while the rule is empty', () => {
    const { view } = setup();
    const { selection } = view.read();
    expect(selection).not.toHaveProperty('rule');
    expect(selection).not.toHaveProperty('ruleNodeIds');
  });

  it('captures the active rule and which selected nodes it owns', () => {
    const { store, view } = setup();
    view.hydrate({ selection: { operatorNodeIds: ['op-a', 'op-b'] } });
    store.set(operatorRuleAtom, rule);
    store.set(ruleSelectedNodeIdsAtom, new Set(['op-a']));

    expect(view.read().selection).toMatchObject({
      operatorNodeIds: ['op-a', 'op-b'],
      rule,
      ruleNodeIds: ['op-a'],
    });
  });

  it('restores the rule and keeps manual selections out of rule ownership', () => {
    const { store, view } = setup();
    view.hydrate({
      selection: { operatorNodeIds: ['op-a', 'op-b'], rule, ruleNodeIds: ['op-a'] },
    });

    expect(store.get(operatorRuleAtom)).toEqual(rule);
    expect(store.get(ruleSelectedNodeIdsAtom)).toEqual(new Set(['op-a']));
  });

  it('drops owned ids that are not part of the restored selection', () => {
    const { store, view } = setup();
    view.hydrate({ selection: { operatorNodeIds: ['op-a'], rule, ruleNodeIds: ['op-a', 'gone'] } });

    expect(store.get(ruleSelectedNodeIdsAtom)).toEqual(new Set(['op-a']));
  });

  it('keeps a node the user deselected owned so the rule does not select it again', () => {
    const { store, view } = setup();
    // op-b matches the rule but was turned off by hand, so it is owned yet not selected.
    view.hydrate({ selection: { operatorNodeIds: ['op-a'], rule, ruleNodeIds: ['op-a', 'op-b'] } });

    expect(store.get(ruleSelectedNodeIdsAtom)).toEqual(new Set(['op-a', 'op-b']));
  });

  it('clears a rule left over in the session when the link has none', () => {
    const { store, view } = setup();
    store.set(operatorRuleAtom, rule);
    store.set(ruleSelectedNodeIdsAtom, new Set(['op-a']));

    view.hydrate({ selection: { operatorNodeIds: ['op-b'] } });

    expect(store.get(operatorRuleAtom)).toEqual(EMPTY_OPERATOR_RULE);
    expect(store.get(ruleSelectedNodeIdsAtom).size).toBe(0);
  });

  it('clears a leftover rule when the link has a selection with no operators', () => {
    const { store, view } = setup();
    store.set(operatorRuleAtom, rule);
    store.set(ruleSelectedNodeIdsAtom, new Set(['op-a']));

    view.hydrate({ selection: { planId: 'plan-1' } });

    expect(store.get(operatorRuleAtom)).toEqual(EMPTY_OPERATOR_RULE);
    expect(store.get(ruleSelectedNodeIdsAtom).size).toBe(0);
  });

  it('leaves the rule alone when only other controls are hydrated', () => {
    const { store, view } = setup();
    store.set(operatorRuleAtom, rule);

    view.hydrate({ timeline: { longEntityDensity: LONG_ENTITY_DENSITY_DEFAULT } });

    expect(store.get(operatorRuleAtom)).toEqual(rule);
  });
});
