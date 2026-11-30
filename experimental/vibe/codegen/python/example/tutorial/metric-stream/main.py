# SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

import quent_tutorial_metric_stream as quent


def main() -> None:
    with quent.Context() as context:
        worker = context.worker_observer().handle()
        worker.started()

        queue_depth = context.queue_depth_observer().handle()
        queue_depth.initialized(worker=worker)

        queue_depth.enqueued(value=1, priority=3)
        queue_depth.enqueued(value=2, priority=1)
        queue_depth.dequeued(value=1, context={"consumer": "worker-1"})


if __name__ == "__main__":
    main()
