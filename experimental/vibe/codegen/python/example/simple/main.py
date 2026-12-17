# SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

from pathlib import Path
from uuid import UUID

import quent_simple as quent


def record_example() -> UUID:
    with quent.Context(quent.ExporterOptions.ndjson(Path("./events"))) as context:
        context_id = context.id
        server = context.server_observer().handle()
        server.booted()

        pool = context.thread_pool_observer().handle()
        pool.created(process=server)
        thread = context.thread_observer().handle()
        thread.started(pool=pool)

        mib = 1024 * 1024
        memory = context.memory_pool_observer().handle()
        memory.created(limits={"bytes": 256 * mib})

        connection = context.connection_observer().handle()
        connection.opened(
            peer={"host": "localhost", "port": 8080},
            session=UUID(int=0),
            host=server,
        )
        connection.transfer(bytes=1234, meta=None)

        (
            context.query_observer()
            .handle()
            .submitted(text="select 1", connection=connection)
            .running(
                rows=10,
                thread={"target": thread, "data": {}},
                memory={"target": memory, "data": {"bytes": 64 * mib}},
            )
            .ready(ok=True)
        )
        connection.closed()

    return context_id


def main() -> None:
    print(record_example(), flush=True)


if __name__ == "__main__":
    main()
