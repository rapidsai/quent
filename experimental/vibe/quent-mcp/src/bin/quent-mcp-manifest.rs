// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use quent_mcp::QuentMcpServer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = QuentMcpServer::new("http://localhost:8080/api")?;
    let arguments = std::env::args().collect::<Vec<_>>();
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(&server.agent_tool_manifest())?
    );
    let markdown = server.agent_tool_manifest_markdown();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let outputs = [
        (root.join("tool-manifest.json"), json.as_str()),
        (root.join("TOOLS.md"), markdown.as_str()),
    ];
    if arguments.iter().any(|argument| argument == "--write") {
        for (path, content) in outputs {
            std::fs::write(path, content)?;
        }
    } else if arguments.iter().any(|argument| argument == "--check") {
        for (path, expected) in outputs {
            let actual = std::fs::read_to_string(&path)?;
            if actual != expected {
                return Err(format!("generated artifact is stale: {}", path.display()).into());
            }
        }
    } else if arguments.iter().any(|argument| argument == "--markdown") {
        print!("{markdown}");
    } else {
        print!("{json}");
    }
    Ok(())
}
