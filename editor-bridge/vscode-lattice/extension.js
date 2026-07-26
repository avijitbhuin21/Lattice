// Lattice editor bridge: forwards the big-win refactors (rename, move) to
// the `lat` structured edit API as typed operations, so human edits carry
// intent instead of being reverse-engineered from text diffs.
const vscode = require("vscode");
const cp = require("child_process");
const path = require("path");
const fs = require("fs");

function repoRoot(doc) {
  const folder = vscode.workspace.getWorkspaceFolder(doc.uri);
  return folder ? folder.uri.fsPath : path.dirname(doc.uri.fsPath);
}

function relPath(doc) {
  const root = repoRoot(doc);
  return path.relative(root, doc.uri.fsPath).replace(/\\/g, "/");
}

function runLat(cwd, args) {
  return new Promise((resolve, reject) => {
    cp.execFile("lat", args, { cwd }, (err, stdout, stderr) => {
      if (err) reject(new Error(stderr || stdout || String(err)));
      else resolve(stdout.trim());
    });
  });
}

async function renameSymbol() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  const doc = editor.document;
  const range = doc.getWordRangeAtPosition(editor.selection.active);
  if (!range) return;
  const oldName = doc.getText(range);
  const newName = await vscode.window.showInputBox({
    prompt: `Rename '${oldName}' to (typed op, refs rewritten repo-wide)`,
    value: oldName,
  });
  if (!newName || newName === oldName) return;
  await doc.save();
  try {
    const out = await runLat(repoRoot(doc), [
      "edit", "rename", relPath(doc), oldName, newName,
      "--refs", "-m", `Rename ${oldName} to ${newName} (editor)`,
    ]);
    vscode.window.showInformationMessage(`Lattice: ${out.split("\n")[0]}`);
    await vscode.commands.executeCommand("workbench.action.files.revert");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice rename failed: ${e.message}`);
  }
}

async function moveDecl() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  const doc = editor.document;
  const range = doc.getWordRangeAtPosition(editor.selection.active);
  if (!range) return;
  const name = doc.getText(range);
  const target = await vscode.window.showInputBox({
    prompt: `Move declaration '${name}' to file (repo-relative path)`,
  });
  if (!target) return;
  await doc.save();
  try {
    const out = await runLat(repoRoot(doc), [
      "edit", "move", relPath(doc), target, name,
      "-m", `Move ${name} to ${target} (editor)`,
    ]);
    vscode.window.showInformationMessage(`Lattice: ${out.split("\n")[0]}`);
    await vscode.commands.executeCommand("workbench.action.files.revert");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice move failed: ${e.message}`);
  }
}

async function pickAndShow(title, output) {
  const doc = await vscode.workspace.openTextDocument({ content: output, language: "text" });
  await vscode.window.showTextDocument(doc, { preview: true });
  vscode.window.setStatusBarMessage(title, 4000);
}

async function outlineFile() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  try {
    const out = await runLat(repoRoot(editor.document), ["outline", relPath(editor.document)]);
    await pickAndShow("Lattice outline", out || "(no declarations)");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice outline failed: ${e.message}`);
  }
}

async function symbolAtCursor(editor) {
  const range = editor.document.getWordRangeAtPosition(editor.selection.active);
  return range ? editor.document.getText(range) : null;
}

async function defAtCursor() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  const name = await symbolAtCursor(editor);
  if (!name) return;
  try {
    const out = await runLat(repoRoot(editor.document), ["def", name]);
    await pickAndShow(`Lattice def ${name}`, out || "(not found)");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice def failed: ${e.message}`);
  }
}

async function refsAtCursor() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  const name = await symbolAtCursor(editor);
  if (!name) return;
  try {
    const out = await runLat(repoRoot(editor.document), ["refs", name]);
    await pickAndShow(`Lattice refs ${name}`, out || "(no references)");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice refs failed: ${e.message}`);
  }
}

async function semanticSearch() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  const q = await vscode.window.showInputBox({ prompt: "Lattice semantic search" });
  if (!q) return;
  try {
    const out = await runLat(repoRoot(editor.document), ["search", q]);
    await pickAndShow(`Lattice search: ${q}`, out || "(no hits)");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice search failed: ${e.message}`);
  }
}

async function showKnowledge() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) return;
  try {
    const out = await runLat(repoRoot(editor.document), ["know", "list"]);
    await pickAndShow("Lattice knowledge", out || "(no facts recorded)");
  } catch (e) {
    vscode.window.showErrorMessage(`Lattice knowledge failed: ${e.message}`);
  }
}

let serveTerminal = null;
async function openHumanView() {
  const editor = vscode.window.activeTextEditor;
  const folders = vscode.workspace.workspaceFolders;
  const root = editor ? repoRoot(editor.document) : folders && folders[0].uri.fsPath;
  if (!root) return;
  if (!serveTerminal || serveTerminal.exitStatus !== undefined) {
    serveTerminal = vscode.window.createTerminal({ name: "lat serve", cwd: root });
    serveTerminal.sendText("lat serve");
  }
  const token = await waitForToken(root);
  const url = token
    ? `http://127.0.0.1:7420/?token=${encodeURIComponent(token)}`
    : "http://127.0.0.1:7420";
  await vscode.env.openExternal(vscode.Uri.parse(url));
}

/// Poll `.lat/token` briefly: `lat serve` mints it as it starts up.
async function waitForToken(root) {
  const tokenPath = path.join(root, ".lat", "token");
  for (let attempt = 0; attempt < 30; attempt++) {
    try {
      const text = fs.readFileSync(tokenPath, "utf8").trim();
      if (text) return text;
    } catch (e) {
      /* not minted yet */
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  return null;
}

function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand("lattice.renameSymbol", renameSymbol),
    vscode.commands.registerCommand("lattice.moveDecl", moveDecl),
    vscode.commands.registerCommand("lattice.outline", outlineFile),
    vscode.commands.registerCommand("lattice.def", defAtCursor),
    vscode.commands.registerCommand("lattice.refs", refsAtCursor),
    vscode.commands.registerCommand("lattice.search", semanticSearch),
    vscode.commands.registerCommand("lattice.knowledge", showKnowledge),
    vscode.commands.registerCommand("lattice.humanView", openHumanView)
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
