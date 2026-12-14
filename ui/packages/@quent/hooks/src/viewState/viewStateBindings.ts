// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

type FieldBinding<Context, Value> = {
  capture: (context: Context) => Value | undefined;
  restore: (context: Context, value: Value | undefined) => void;
};

function keys<T extends object>(record: T) {
  return Object.keys(record) as (keyof T)[];
}

export function defineFieldBindings<Context>() {
  return function <State extends object>(fields: {
    [K in keyof State]-?: FieldBinding<Context, State[K]>;
  }): FieldBinding<Context, Partial<State>> {
    const fieldKeys = keys(fields);
    return {
      capture(context) {
        const state: Partial<State> = {};
        function captureField<K extends keyof State>(key: K) {
          const value = fields[key].capture(context);
          if (value !== undefined) {
            state[key] = value;
          }
        }
        fieldKeys.forEach(captureField);
        return Object.keys(state).length > 0 ? state : undefined;
      },
      restore(context, state) {
        for (const key of fieldKeys) {
          fields[key].restore(context, state?.[key]);
        }
      },
    };
  };
}
