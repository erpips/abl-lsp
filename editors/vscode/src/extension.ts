import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const config = vscode.workspace.getConfiguration("ablLsp");
  const command = config.get<string>("serverPath") || "abl-lsp";

  const serverOptions: ServerOptions = {
    run: { command, transport: TransportKind.stdio },
    debug: {
      command,
      transport: TransportKind.stdio,
      options: { env: { ...process.env, ABL_LSP_LOG: "debug" } },
    },
  };

  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "abl" },
      { scheme: "untitled", language: "abl" },
    ],
  };

  client = new LanguageClient("ablLsp", "ABL LSP", serverOptions, clientOptions);
  context.subscriptions.push(
    vscode.commands.registerCommand("ablLsp.restart", () => client?.restart()),
  );
  await client.start();
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}
