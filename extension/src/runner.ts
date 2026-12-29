import { spawn } from "child_process";
import * as readline from "readline";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";

export type StreamEvent =
  | { type: "start"; command: string; model: string; base_url: string }
  | { type: "token"; text: string }
  | {
      type: "result";
      file: string;
      proposed: string;
      diff: string;
      added: number;
      removed: number;
      has_changes: boolean;
    }
  | { type: "error"; message: string }
  | { type: "done" };

export function resolveBinaryPath(extensionPath: string): string {
  const cfg = vscode.workspace.getConfiguration("localCoder");
  const configured = cfg.get<string>("binaryPath", "").trim();
  if (configured) {
    return configured;
  }

  const exeName = process.platform === "win32" ? "local-coder.exe" : "local-coder";
  const workspaceFolders = vscode.workspace.workspaceFolders ?? [];

  const candidates: string[] = [];
  candidates.push(path.join(extensionPath, "bin", exeName));
  for (const folder of workspaceFolders) {
    candidates.push(path.join(folder.uri.fsPath, "rust-core", "target", "release", exeName));
    candidates.push(path.join(folder.uri.fsPath, "rust-core", "target", "debug", exeName));
  }

  // Fallback relative to extension directory (Project_Y/extension -> Project_Y/rust-core)
  candidates.push(path.join(extensionPath, "..", "rust-core", "target", "release", exeName));
  candidates.push(path.join(extensionPath, "..", "rust-core", "target", "debug", exeName));

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }

  return exeName;
}

export function runLocalCoder(
  binaryPath: string,
  args: string[],
  token: vscode.CancellationToken,
  onEvent: (event: StreamEvent) => void
): Promise<void> {
  return new Promise((resolve, reject) => {
    const child = spawn(binaryPath, args, { stdio: ["ignore", "pipe", "pipe"] });
    let stderrBuf = "";
    let lastErrorEvent: string | undefined;

    const cancelDisposable = token.onCancellationRequested(() => {
      child.kill();
    });

    const rl = readline.createInterface({ input: child.stdout });
    rl.on("line", (line) => {
      const trimmed = line.trim();
      if (!trimmed) {
        return;
      }
      try {
        const event = JSON.parse(trimmed) as StreamEvent;
        if (event.type === "error") {
          lastErrorEvent = event.message;
        }
        onEvent(event);
      } catch {
        // Ignore non-JSON noise if any
      }
    });

    child.stderr.on("data", (chunk: Buffer) => {
      stderrBuf += chunk.toString("utf8");
    });

    child.on("error", (err) => {
      cancelDisposable.dispose();
      rl.close();
      reject(
        new Error(
          `Failed to launch "${binaryPath}": ${err.message}. Build rust-core first (cargo build) or set localCoder.binaryPath.`
        )
      );
    });

    child.on("close", (code) => {
      cancelDisposable.dispose();
      rl.close();
      if (token.isCancellationRequested) {
        reject(new Error("Cancelled by user."));
        return;
      }
      if (code === 0) {
        resolve();
      } else {
        reject(
          new Error(
            lastErrorEvent || stderrBuf.trim() || `local-coder exited with code ${code}.`
          )
        );
      }
    });
  });
}
