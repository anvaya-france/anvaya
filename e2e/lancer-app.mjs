// Lance anvaya (`tauri dev`) sur une base temporaire, avec le débogage WebView2 activé.
import { spawn, execSync } from "node:child_process";
import { createWriteStream, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import { join } from "node:path";

import { pause } from "./cdp.mjs";

export const PORT_DEBOGAGE = 9223;
const PORT_ANGULAR = 1420;

function portOccupe(port) {
  return new Promise((ok) => {
    const socket = createConnection({ port, host: "127.0.0.1" });
    socket.once("connect", () => {
      socket.destroy();
      ok(true);
    });
    socket.once("error", () => ok(false));
  });
}

/** Processus Windows : PID, PID parent et nom. */
function processusWindows() {
  const sortie = execSync(
    'powershell -NoProfile -Command "Get-CimInstance Win32_Process | ForEach-Object { \\"$($_.ProcessId);$($_.ParentProcessId);$($_.Name)\\" }"',
    { encoding: "utf8" },
  );
  return sortie
    .split(/\r?\n/)
    .filter(Boolean)
    .map((l) => {
      const [pid, parent, nom] = l.split(";");
      return { pid: Number(pid), parent: Number(parent), nom };
    });
}

/** PID du premier descendant nommé `nom` du processus `racine` (l'app lancée par ce test, pas une autre). */
function pidDescendant(racine, noms) {
  const liste = processusWindows();
  const aVisiter = [racine];
  while (aVisiter.length) {
    const parent = aVisiter.shift();
    for (const p of liste.filter((x) => x.parent === parent)) {
      if (noms.includes(p.nom.toLowerCase())) return p.pid;
      aVisiter.push(p.pid);
    }
  }
  return null;
}

function processusActif(pid) {
  try {
    return execSync(`tasklist /FI "PID eq ${pid}" /NH`, { encoding: "utf8" }).includes(String(pid));
  } catch {
    return false;
  }
}

async function pageDisponible() {
  try {
    const cibles = await (await fetch(`http://127.0.0.1:${PORT_DEBOGAGE}/json`)).json();
    return cibles.some((c) => c.type === "page" && c.url.startsWith(`http://localhost:${PORT_ANGULAR}`));
  } catch {
    return false;
  }
}

/**
 * Démarre l'application. Si le serveur Angular tourne déjà (npm start), il est réutilisé.
 * @returns {Promise<{ arreter: () => Promise<void> }>}
 */
export async function lancerApp({ racine, dossierDonnees, dossierCaptures }) {
  if (await portOccupe(PORT_DEBOGAGE)) {
    throw new Error(
      `Le port ${PORT_DEBOGAGE} est déjà utilisé : fermez l'instance d'anvaya lancée pour les tests.`,
    );
  }

  // Le CLI Tauri est lancé directement par Node : pas de shell, pas d'arguments à échapper.
  const args = [join(racine, "node_modules", "@tauri-apps", "cli", "tauri.js"), "dev"];
  if (await portOccupe(PORT_ANGULAR)) {
    const config = join(dossierDonnees, "tauri.e2e.json");
    writeFileSync(config, JSON.stringify({ build: { beforeDevCommand: "" } }));
    args.push("--config", config);
  }

  const journal = createWriteStream(join(dossierCaptures, "tauri.log"));
  const processus = spawn(process.execPath, args, {
    cwd: racine,
    env: {
      ...process.env,
      ANVAYA_DATA_DIR: dossierDonnees,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT_DEBOGAGE}`,
    },
  });
  processus.stdout.pipe(journal);
  processus.stderr.pipe(journal);

  /**
   * Arrêt propre : la fenêtre reçoit une demande de fermeture (comme un clic sur ✕),
   * ce qui déclenche la sauvegarde automatique ; puis tout l'arbre de processus est arrêté.
   */
  const arreter = async () => {
    // Le binaire porte le nom du paquet Rust (`anvaya`).
    const pidApp = pidDescendant(processus.pid, ["anvaya.exe"]);
    if (pidApp) {
      try {
        execSync(`taskkill /PID ${pidApp}`, { stdio: "ignore" });
      } catch {
        // Déjà arrêtée.
      }
      const fin = Date.now() + 15000;
      while (Date.now() < fin && processusActif(pidApp)) await pause(250);
    }
    try {
      execSync(`taskkill /PID ${processus.pid} /T /F`, { stdio: "ignore" });
    } catch {
      // Déjà arrêté.
    }
  };

  // La première compilation Rust peut prendre plusieurs minutes.
  const fin = Date.now() + 10 * 60 * 1000;
  while (!(await pageDisponible())) {
    if (processus.exitCode !== null) {
      throw new Error(`tauri dev s'est arrêté (code ${processus.exitCode}) : voir ${dossierCaptures}\\tauri.log`);
    }
    if (Date.now() > fin) {
      arreter();
      throw new Error("L'application n'a pas démarré à temps.");
    }
    await pause(1000);
  }
  await pause(1500); // laisse Angular démarrer
  return { arreter };
}
