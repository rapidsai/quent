/*
 * SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
 * SPDX-License-Identifier: Apache-2.0
 */

#include "quent-readme-cpp-bridge/gen/quent.hpp"

int main() {
  auto context = quent::Context::ndjson("./events");
  auto task = context.task_observer()->handle();
  task.running();
  task.paused(quent::task::Paused{.reason = "no input"});
  task.running();
  task.finished();

  context.task_fsm_observer()
      ->handle()
      .running()
      .paused(quent::task_fsm::Paused{.reason = "no input"})
      .running()
      .finished();
}
