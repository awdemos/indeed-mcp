# Indeed MCP Server

[![Sponsor on GitHub](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/awdemos)

An MCP (Model Context Protocol) server, written in Rust, that gives AI assistants access to Indeed job search. It exposes two tools, job search and job detail, and speaks MCP over stdio (the standard input/output pipes between a client process and the server it spawns), so any client that can start a subprocess can use it.

Built with [rmcp](https://crates.io/crates/rmcp).

## What it does

- `jobs_search`: search Indeed jobs by keyword and location.
- `job_detail`: fetch the full text of one posting.

The server handles the Indeed sign-in flow itself (OAuth, the token-based sign-in scheme, is implemented in `src/oauth.rs`) and calls Indeed's job search API from `src/indeed.rs`.

## Tools

Both tools are defined in `src/main.rs`.

### `jobs_search`

| Parameter   | Type     | Required | Description |
|------------|----------|----------|-------------|
| `keyword`  | `string` | yes      | Job title, keywords, or skill |
| `location` | `string` | no       | City, state, or region |
| `radius`   | `uint32` | no       | Distance from location, in miles |
| `limit`    | `uint32` | no       | Maximum number of results |

### `job_detail`

| Parameter | Type     | Required | Description |
|-----------|----------|----------|-------------|
| `job_id`  | `string` | yes      | Indeed job ID from a search result |

## Setup

### Prerequisites

- A recent stable Rust toolchain ([rustup.rs](https://rustup.rs))
- An Indeed account

### Build and install

```bash
git clone https://github.com/awdemos/indeed-mcp.git
cd indeed-mcp
cargo build --release
```

The binary is at `target/release/indeed-mcp`. You can point your MCP client straight at that path, or install it somewhere on your PATH:

```bash
mkdir -p ~/.local/bin
cp target/release/indeed-mcp ~/.local/bin/
```

If your client resolves the command by name rather than by full path, `~/.local/bin` has to be on your PATH.

### Sign in

On first use the server opens a browser window for Indeed OAuth authorization. Sign in and approve the requested scopes (the permissions the token grants). The resulting token is cached on disk so later runs do not prompt again. Because the browser is opened by the server process, you need to run the server on a machine where you can complete a sign-in; on a headless or remote host, do the first sign-in there through a browser you can reach, or copy the cached token over.

## MCP client configuration

The server takes no arguments and exchanges JSON-RPC (the message format MCP uses) over stdin and stdout. Configure your client to spawn the binary as a subprocess.

Generic stdio entry:

```json
{
  "mcpServers": {
    "indeed": {
      "command": "/home/youruser/.local/bin/indeed-mcp"
    }
  }
}
```

Where that goes, and how the shape differs:

| Client | Config file | Notes |
|--------|-------------|-------|
| assistant-code | `~/.assistant-model/settings.json` | Under `mcpServers`, add `"type": "stdio"` |
| Codex CLI | `.codex/settings.json` in the project root | Under `mcpServers`, add `"type": "stdio"` |
| assistant-desktop | `assistant_desktop_config.json` | Under `mcpServers`, no `type` field |
| Continue (VS Code / JetBrains) | `~/.continue/config.json` | Nested under `experimental.mcpServers`, with `"type": "stdio"` |
| Cursor | Settings, Features, MCP Servers | Enter type `stdio`, name `indeed`, and the binary path |
| OpenCode | `opencode.json` | Under `mcp`, with `"type": "local"` and `"command"` as an array containing the binary path |

To check the server starts at all, send an `initialize` request on stdin and confirm a JSON-RPC response comes back on stdout.

## How it works

1. The MCP client sends a `jobs_search` or `job_detail` request.
2. The server looks for a cached OAuth token, refreshing it if it has expired.
3. It queries the Indeed job search API with that token.
4. It returns structured JSON results to the assistant.

## Repository layout

- `src/main.rs`: MCP server, tool definitions, request handling
- `src/indeed.rs`: calls to the Indeed job search API
- `src/oauth.rs`: Indeed OAuth flow and token caching
- `AGENTS.md`: notes for AI coding agents working on this repo

## License

MIT

## Links

- Repository: https://github.com/awdemos/indeed-mcp
- Homepage: https://kvcachestore.com
