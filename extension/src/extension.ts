import * as path from "path";
import * as vscode from "vscode";
import { DIFF_SCHEME, ProposedDiffProvider } from "./diffProvider";
import { resolveBinaryPath, runLocalCoder } from "./runner";

export function activate(context: vscode.ExtensionContext): void {
  const outputChannel = vscode.window.createOutputChannel("Local Coder");
  const diffProvider = new ProposedDiffProvider();

  context.subscriptions.push(
    outputChannel,
    vscode.workspace.registerTextDocumentContentProvider(DIFF_SCHEME, diffProvider)
  );

  const askCmd = vscode.commands.registerCommand("localCoder.ask", async () => {
    const prompt = await vscode.window.showInputBox({
      title: "Local Coder: Ask",
      prompt: "Ask your local model a question",
      placeHolder: "Explain how async/await works in this file",
      ignoreFocusOut: true,
    });
    if (!prompt?.trim()) {
      return;
    }

    const cfg = vscode.workspace.getConfiguration("localCoder");
    const baseUrl = cfg.get<string>("baseUrl", "http://127.0.0.1:11434/v1");
    const model = cfg.get<string>("model", "qwen2.5-coder:7b");
    const binaryPath = resolveBinaryPath(context.extensionPath);

    const args = ["--base-url", baseUrl, "--model", model, "--json", "ask", prompt.trim()];

    const activeEditor = vscode.window.activeTextEditor;
    if (
      activeEditor &&
      !activeEditor.document.isUntitled &&
      activeEditor.document.uri.scheme === "file"
    ) {
      args.push("--context", activeEditor.document.uri.fsPath);
    }

    outputChannel.clear();
    outputChannel.show(true);
    outputChannel.appendLine(`[Local Coder] Model: ${model} (${baseUrl})\n`);

    await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Notification,
        title: "Local Coder: Generating answer...",
        cancellable: true,
      },
      async (_progress, token) => {
        try {
          await runLocalCoder(binaryPath, args, token, (event) => {
            if (event.type === "token") {
              outputChannel.append(event.text);
            } else if (event.type === "done") {
              outputChannel.appendLine("\n\n[Done]");
            } else if (event.type === "error") {
              outputChannel.appendLine(`\n[Error] ${event.message}`);
            }
          });
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          if (message !== "Cancelled by user.") {
            vscode.window.showErrorMessage(`Local Coder: ${message}`);
          }
        }
      }
    );
  });

  const editCmd = vscode.commands.registerCommand("localCoder.editCurrentFile", async () => {
    const editor = vscode.window.activeTextEditor;
    if (
      !editor ||
      editor.document.isUntitled ||
      editor.document.uri.scheme !== "file"
    ) {
      vscode.window.showWarningMessage("Local Coder: Open a saved file before running Edit.");
      return;
    }

    const instruction = await vscode.window.showInputBox({
      title: "Local Coder: Edit Current File",
      prompt: `Describe how to edit ${path.basename(editor.document.uri.fsPath)}`,
      placeHolder: "Add error handling and concise doc comments",
      ignoreFocusOut: true,
    });
    if (!instruction?.trim()) {
      return;
    }

    const doc = editor.document;
    if (doc.isDirty) {
      const saved = await doc.save();
      if (!saved) {
        vscode.window.showWarningMessage("Local Coder: Save failed; aborting edit.");
        return;
      }
    }

    const cfg = vscode.workspace.getConfiguration("localCoder");
    const baseUrl = cfg.get<string>("baseUrl", "http://127.0.0.1:11434/v1");
    const model = cfg.get<string>("model", "qwen2.5-coder:7b");
    const binaryPath = resolveBinaryPath(context.extensionPath);

    const args = [
      "--base-url",
      baseUrl,
      "--model",
      model,
      "--json",
      "edit",
      doc.uri.fsPath,
      "-p",
      instruction.trim(),
    ];

    let proposed: string | undefined;
    let added = 0;
    let removed = 0;
    let hasChanges = false;

    await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Notification,
        title: `Local Coder: Editing ${path.basename(doc.uri.fsPath)}...`,
        cancellable: true,
      },
      async (progress, token) => {
        let charsReceived = 0;
        try {
          await runLocalCoder(binaryPath, args, token, (event) => {
            if (event.type === "token") {
              charsReceived += event.text.length;
              progress.report({ message: `Streaming (${charsReceived} chars)...` });
            } else if (event.type === "result") {
              proposed = event.proposed;
              added = event.added;
              removed = event.removed;
              hasChanges = event.has_changes;
            }
          });
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          if (message !== "Cancelled by user.") {
            vscode.window.showErrorMessage(`Local Coder: ${message}`);
          }
        }
      }
    );

    if (proposed === undefined) {
      return;
    }

    if (!hasChanges) {
      vscode.window.showInformationMessage("Local Coder: Model proposed no changes.");
      return;
    }

    const previewUri = vscode.Uri.from({
      scheme: DIFF_SCHEME,
      path: `${doc.uri.path}.proposed`,
      query: String(Date.now()),
    });
    diffProvider.setContent(previewUri, proposed);

    await vscode.commands.executeCommand(
      "vscode.diff",
      doc.uri,
      previewUri,
      `${path.basename(doc.uri.fsPath)} (Current ↔ Local Coder: +${added} / -${removed})`
    );

    const choice = await vscode.window.showInformationMessage(
      `Local Coder proposed +${added} / -${removed} lines for ${path.basename(doc.uri.fsPath)}.`,
      "Apply Changes",
      "Discard"
    );

    if (choice === "Apply Changes") {
      const fullRange = new vscode.Range(
        doc.positionAt(0),
        doc.positionAt(doc.getText().length)
      );
      const edit = new vscode.WorkspaceEdit();
      edit.replace(doc.uri, fullRange, proposed);
      const ok = await vscode.workspace.applyEdit(edit);
      if (ok) {
        vscode.window.showInformationMessage("Local Coder: Changes applied (unsaved).");
      }
    }

    diffProvider.deleteContent(previewUri);
  });

  context.subscriptions.push(askCmd, editCmd);
}

export function deactivate(): void {}
