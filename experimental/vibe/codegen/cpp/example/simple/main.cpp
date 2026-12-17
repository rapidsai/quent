/*
 * SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
 * SPDX-License-Identifier: Apache-2.0
 */

#include "quent-simple-cpp-bridge/gen/quent.hpp"

#include <iostream>

static auto record_example() {
  auto context = quent::Context::ndjson("./events");
  auto server = context.server_observer()->handle();
  server.booted();

  auto pool = context.thread_pool_observer()->handle();
  pool.created(quent::thread_pool::Created{.process = server.id()});
  auto thread = context.thread_observer()->handle();
  thread.started(quent::thread::Started{.pool = pool.id()});

  constexpr std::uint64_t mib = 1024 * 1024;
  auto memory = context.memory_pool_observer()->handle();
  memory.created(quent::memory_pool::Created{
      .limits = quent::records::MemoryPoolBounds{.bytes = 256 * mib}});

  auto connection = context.connection_observer()->handle();
  connection.opened(quent::connection::Opened{
      .peer = quent::records::Endpoint{.host = "localhost", .port = 8080},
      .session = quent::nil_uuid(),
      .host = server.id(),
  });
  connection.transfer(
      quent::connection::Transfer{.bytes = 1234, .meta = std::nullopt});

  context.query_observer()
      ->handle()
      .submitted(quent::query::Submitted{
          .text = "select 1",
          .connection = connection.id(),
      })
      .running(quent::query::Running{
          .rows = 10,
          .thread =
              quent::refs::ThreadUsageRef{
                  .target = thread.id(),
                  .data = quent::records::ThreadUsage{},
              },
          .memory =
              quent::refs::MemoryPoolUsageRef{
                  .target = memory.id(),
                  .data = quent::records::MemoryPoolUsage{.bytes = 64 * mib},
              },
      })
      .ready(quent::query::Ready{.ok = true});
  connection.closed();

  return context.id();
}

int main() {
  const auto context_id = record_example();
  std::cout << quent::to_string(context_id) << std::endl;
}
