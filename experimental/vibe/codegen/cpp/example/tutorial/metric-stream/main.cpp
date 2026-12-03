/*
 * SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
 * SPDX-License-Identifier: Apache-2.0
 */

#include "quent-tutorial-metric-stream-cpp-bridge/gen/quent.hpp"

#include <utility>

int main() {
  auto context = quent::Context::none();

  auto worker = context.worker_observer()->handle();
  worker.started();

  auto queue_depth = context.queue_depth_observer()->handle();
  queue_depth.initialized(
      quent::queue_depth::Initialized{.worker = worker.id()});

  queue_depth.enqueued(quent::queue_depth::Enqueued{.value = 1, .priority = 3});
  queue_depth.enqueued(quent::queue_depth::Enqueued{.value = 2, .priority = 1});

  quent::DynamicAttributes details;
  details.add("consumer", "worker-1");
  queue_depth.dequeued(
      quent::queue_depth::Dequeued{.value = 1, .context = std::move(details)});

  return 0;
}
