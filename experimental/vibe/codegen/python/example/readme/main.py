# SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

from pathlib import Path

import quent_readme as quent


def main() -> None:
    with quent.Context(quent.ExporterOptions.ndjson(Path("./events"))) as context:
        task = context.task_observer().handle()
        task.running()
        task.paused(reason="no input")
        task.running()
        task.finished()

        (
            context.task_fsm_observer()
            .handle()
            .running()
            .paused(reason="no input")
            .running()
            .finished()
        )


if __name__ == "__main__":
    main()
