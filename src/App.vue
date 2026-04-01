<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type PortEntry = {
  id: string;
  pid: number;
  command: string;
  owner: string;
  port: number;
  bindings: string[];
  displayHost: string;
  state: "LISTEN";
  terminable: boolean;
};

type TerminationResult = {
  pid: number;
  ok: boolean;
  message: string;
};

const searchQuery = ref("");
const ports = ref<PortEntry[]>([]);
const selectedId = ref<string>("");
const isLoading = ref(true);
const isRefreshing = ref(false);
const isTerminating = ref(false);
const errorMessage = ref("");
const flashMessage = ref("");
const lastUpdatedAt = ref<string>("");

let unlistenRefresh: (() => void) | null = null;

const filteredPorts = computed(() => {
  const query = searchQuery.value.trim().toLowerCase();

  if (!query) {
    return ports.value;
  }

  return ports.value.filter((entry) => {
    const haystack = [
      entry.port,
      entry.pid,
      entry.command,
      entry.owner,
      entry.displayHost,
      ...entry.bindings,
    ]
      .join(" ")
      .toLowerCase();

    return haystack.includes(query);
  });
});

const selectedPort = computed(() => {
  return (
    filteredPorts.value.find((entry) => entry.id === selectedId.value) ??
    ports.value.find((entry) => entry.id === selectedId.value) ??
    filteredPorts.value[0] ??
    null
  );
});

const summary = computed(() => {
  const totalPorts = ports.value.length;
  const visiblePorts = filteredPorts.value.length;

  if (!searchQuery.value.trim()) {
    return `待受 ${totalPorts} 件`;
  }

  return `${visiblePorts} 件 / 全 ${totalPorts} 件`;
});

function formatTime(value: string) {
  if (!value) {
    return "Not loaded yet";
  }

  return new Intl.DateTimeFormat("ja-JP", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(new Date(value));
}

function syncSelection(nextEntries: PortEntry[]) {
  if (nextEntries.some((entry) => entry.id === selectedId.value)) {
    return;
  }

  selectedId.value = nextEntries[0]?.id ?? "";
}

watch(filteredPorts, (nextEntries) => {
  syncSelection(nextEntries.length ? nextEntries : ports.value);
});

async function refreshPorts(options: { silent?: boolean } = {}) {
  const silent = options.silent ?? false;

  if (silent) {
    isRefreshing.value = true;
  } else {
    isLoading.value = true;
    errorMessage.value = "";
  }

  try {
    const entries = await invoke<PortEntry[]>("list_ports");
    ports.value = entries;
    syncSelection(filteredPorts.value.length ? filteredPorts.value : entries);
    lastUpdatedAt.value = new Date().toISOString();

    if (!entries.length) {
      flashMessage.value = "No TCP listeners are currently visible to this user.";
    } else if (!silent) {
      flashMessage.value = "";
    }
  } catch (error) {
    errorMessage.value =
      error instanceof Error ? error.message : "Failed to load TCP listeners.";
  } finally {
    isLoading.value = false;
    isRefreshing.value = false;
  }
}

async function terminateSelected() {
  const entry = selectedPort.value;

  if (!entry || !entry.terminable || isTerminating.value) {
    return;
  }

  const confirmed = window.confirm(
    `Port ${entry.port} (${entry.command}, PID ${entry.pid}) を終了しますか？`
  );

  if (!confirmed) {
    return;
  }

  isTerminating.value = true;
  errorMessage.value = "";
  flashMessage.value = "";

  try {
    const result = await invoke<TerminationResult>("terminate_process", {
      pid: entry.pid,
    });

    if (result.ok) {
      flashMessage.value = result.message;
      await refreshPorts({ silent: true });
    } else {
      errorMessage.value = result.message;
    }
  } catch (error) {
    errorMessage.value =
      error instanceof Error ? error.message : "Failed to terminate process.";
  } finally {
    isTerminating.value = false;
  }
}

onMounted(async () => {
  await refreshPorts();

  unlistenRefresh = await listen("ports:refresh", async () => {
    await refreshPorts({ silent: true });
  });

  window.addEventListener("focus", handleWindowFocus);
});

onBeforeUnmount(() => {
  window.removeEventListener("focus", handleWindowFocus);
  unlistenRefresh?.();
});

function handleWindowFocus() {
  void refreshPorts({ silent: true });
}
</script>

<template>
  <main class="shell">
    <section class="hero">
      <div class="hero-copy">
        <p class="eyebrow">macOS utility</p>
        <h1>Port Manager</h1>
        <p class="hero-text">
          今この Mac で待受中の TCP port を把握し、不要な listener をその場で整理します。
        </p>
      </div>

      <div class="hero-metrics">
        <div class="metric-card">
          <span class="metric-label">Visible</span>
          <strong>{{ filteredPorts.length }}</strong>
        </div>
        <div class="metric-card">
          <span class="metric-label">Updated</span>
          <strong>{{ formatTime(lastUpdatedAt) }}</strong>
        </div>
      </div>
    </section>

    <section class="workspace">
      <header class="toolbar">
        <label class="search">
          <span>Search</span>
          <input
            v-model="searchQuery"
            type="text"
            placeholder="port, process, pid, host"
            spellcheck="false"
          />
        </label>

        <div class="toolbar-meta">
          <span class="summary">{{ summary }}</span>
          <button
            class="secondary-button"
            type="button"
            :disabled="isLoading || isRefreshing"
            @click="refreshPorts({ silent: true })"
          >
            {{ isRefreshing ? "Refreshing..." : "Refresh" }}
          </button>
        </div>
      </header>

      <div v-if="errorMessage" class="banner error-banner">
        {{ errorMessage }}
      </div>
      <div v-else-if="flashMessage" class="banner info-banner">
        {{ flashMessage }}
      </div>

      <div class="content-grid">
        <section class="table-card">
          <div v-if="isLoading" class="empty-state">
            <p class="empty-title">Loading TCP listeners…</p>
            <p class="empty-body">`lsof` の結果を読み込んでいます。</p>
          </div>

          <div v-else-if="!filteredPorts.length" class="empty-state">
            <p class="empty-title">No matching ports</p>
            <p class="empty-body">
              検索条件を変えるか、Refresh で現在の待受状態を再取得してください。
            </p>
          </div>

          <div v-else class="table-shell">
            <table>
              <thead>
                <tr>
                  <th>Port</th>
                  <th>Process</th>
                  <th>PID</th>
                  <th>Host</th>
                  <th>Owner</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="entry in filteredPorts"
                  :key="entry.id"
                  :class="{ active: entry.id === selectedPort?.id }"
                  @click="selectedId = entry.id"
                >
                  <td>
                    <span class="port-pill">{{ entry.port }}</span>
                  </td>
                  <td>
                    <div class="process-cell">
                      <strong>{{ entry.command }}</strong>
                      <span>{{ entry.state }}</span>
                    </div>
                  </td>
                  <td>{{ entry.pid }}</td>
                  <td>{{ entry.displayHost }}</td>
                  <td>{{ entry.owner || "unknown" }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <aside class="detail-card">
          <div v-if="selectedPort" class="detail-shell">
            <div class="detail-header">
              <div>
                <p class="detail-label">Selected listener</p>
                <h2>{{ selectedPort.command }}</h2>
              </div>
              <span class="detail-port">:{{ selectedPort.port }}</span>
            </div>

            <dl class="facts">
              <div class="fact">
                <dt>PID</dt>
                <dd>{{ selectedPort.pid }}</dd>
              </div>
              <div class="fact">
                <dt>Owner</dt>
                <dd>{{ selectedPort.owner || "unknown" }}</dd>
              </div>
              <div class="fact">
                <dt>Host</dt>
                <dd>{{ selectedPort.displayHost }}</dd>
              </div>
              <div class="fact">
                <dt>Bindings</dt>
                <dd>{{ selectedPort.bindings.length }}</dd>
              </div>
            </dl>

            <section class="binding-section">
              <p class="detail-label">Binding addresses</p>
              <ul class="binding-list">
                <li v-for="binding in selectedPort.bindings" :key="binding">
                  {{ binding }}
                </li>
              </ul>
            </section>

            <section class="action-section">
              <button
                class="danger-button"
                type="button"
                :disabled="!selectedPort.terminable || isTerminating"
                @click="terminateSelected"
              >
                {{
                  isTerminating
                    ? "Terminating..."
                    : selectedPort.terminable
                      ? "Terminate Process"
                      : "Cannot Terminate"
                }}
              </button>
              <p class="action-note">
                {{
                  selectedPort.terminable
                    ? "同じユーザーが所有する process に対して SIGTERM を送ります。"
                    : "現在ユーザー権限ではこの process を安全に終了できません。"
                }}
              </p>
            </section>
          </div>

          <div v-else class="empty-state detail-empty">
            <p class="empty-title">Select a port</p>
            <p class="empty-body">一覧から行を選ぶと詳細と終了操作を表示します。</p>
          </div>
        </aside>
      </div>
    </section>
  </main>
</template>

<style>
:root {
  color: #f3eee2;
  background:
    radial-gradient(circle at top left, rgba(232, 125, 55, 0.28), transparent 26%),
    radial-gradient(circle at 85% 15%, rgba(76, 119, 255, 0.22), transparent 24%),
    linear-gradient(160deg, #14181f 0%, #1a2028 55%, #10141b 100%);
  font-family:
    "SF Pro Display",
    "Avenir Next",
    "Helvetica Neue",
    sans-serif;
  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
}

* {
  box-sizing: border-box;
}

html,
body,
#app {
  margin: 0;
  min-height: 100%;
}

body {
  min-height: 100vh;
}

button,
input {
  font: inherit;
}

button {
  cursor: pointer;
}

.shell {
  min-height: 100vh;
  padding: 28px;
}

.hero {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 20px;
}

.hero-copy {
  max-width: 680px;
}

.eyebrow,
.detail-label,
.metric-label {
  margin: 0 0 10px;
  color: #b9c7dc;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.16em;
  text-transform: uppercase;
}

.hero h1 {
  margin: 0;
  color: #fffaf1;
  font-size: clamp(2.6rem, 5vw, 4.4rem);
  line-height: 0.92;
  letter-spacing: -0.05em;
}

.hero-text {
  margin: 14px 0 0;
  max-width: 600px;
  color: #d5dbe5;
  font-size: 1rem;
  line-height: 1.7;
}

.hero-metrics {
  display: flex;
  gap: 14px;
  flex-wrap: wrap;
}

.metric-card,
.toolbar,
.table-card,
.detail-card,
.banner {
  border: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(13, 18, 26, 0.72);
  box-shadow: 0 20px 50px rgba(2, 6, 17, 0.28);
  backdrop-filter: blur(20px);
}

.metric-card {
  min-width: 170px;
  padding: 18px 20px;
  border-radius: 20px;
}

.metric-card strong {
  color: #fff8ed;
  font-size: 1.2rem;
}

.workspace {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.toolbar {
  display: flex;
  align-items: end;
  justify-content: space-between;
  gap: 18px;
  padding: 18px;
  border-radius: 24px;
}

.search {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex: 1;
  max-width: 520px;
}

.search span,
.summary {
  color: #bfd2ef;
  font-size: 0.92rem;
}

.search input {
  width: 100%;
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: 16px;
  padding: 14px 16px;
  color: #fdf8ee;
  background: rgba(255, 255, 255, 0.04);
  outline: none;
  transition:
    border-color 180ms ease,
    background 180ms ease,
    transform 180ms ease;
}

.search input:focus {
  border-color: rgba(239, 155, 90, 0.72);
  background: rgba(255, 255, 255, 0.08);
  transform: translateY(-1px);
}

.toolbar-meta {
  display: flex;
  align-items: center;
  gap: 16px;
}

.secondary-button,
.danger-button {
  border: 0;
  border-radius: 16px;
  padding: 12px 16px;
  font-weight: 700;
  letter-spacing: 0.01em;
  transition:
    transform 180ms ease,
    opacity 180ms ease,
    box-shadow 180ms ease;
}

.secondary-button {
  color: #0f141d;
  background: linear-gradient(135deg, #f4d6b4 0%, #ffb677 100%);
  box-shadow: 0 10px 24px rgba(231, 146, 81, 0.26);
}

.danger-button {
  color: #fff7f4;
  background: linear-gradient(135deg, #f16a58 0%, #b11f29 100%);
  box-shadow: 0 14px 24px rgba(177, 31, 41, 0.24);
}

.secondary-button:hover,
.danger-button:hover {
  transform: translateY(-1px);
}

.secondary-button:disabled,
.danger-button:disabled {
  opacity: 0.48;
  cursor: not-allowed;
  transform: none;
  box-shadow: none;
}

.banner {
  padding: 14px 16px;
  border-radius: 18px;
  color: #f9efe5;
}

.error-banner {
  border-color: rgba(241, 106, 88, 0.4);
  background: rgba(117, 28, 33, 0.38);
}

.info-banner {
  border-color: rgba(95, 171, 255, 0.28);
  background: rgba(25, 58, 96, 0.4);
}

.content-grid {
  display: grid;
  grid-template-columns: minmax(0, 2fr) minmax(320px, 1fr);
  gap: 16px;
}

.table-card,
.detail-card {
  min-height: 560px;
  border-radius: 28px;
  overflow: hidden;
}

.table-shell {
  overflow: auto;
  height: 100%;
}

table {
  width: 100%;
  border-collapse: collapse;
}

thead th {
  position: sticky;
  top: 0;
  z-index: 1;
  padding: 16px 18px;
  color: #8ea6cb;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.14em;
  text-align: left;
  text-transform: uppercase;
  background: rgba(16, 21, 30, 0.95);
}

tbody tr {
  cursor: pointer;
  transition:
    background 180ms ease,
    transform 180ms ease;
}

tbody tr:hover {
  background: rgba(255, 255, 255, 0.03);
}

tbody tr.active {
  background: linear-gradient(90deg, rgba(238, 137, 67, 0.16), rgba(55, 92, 191, 0.16));
}

tbody td {
  padding: 18px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  color: #edf1f7;
  vertical-align: middle;
}

.port-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 72px;
  padding: 8px 12px;
  border-radius: 999px;
  color: #fff8ef;
  font-weight: 700;
  background: linear-gradient(135deg, rgba(255, 156, 96, 0.26), rgba(99, 136, 255, 0.22));
}

.process-cell {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.process-cell strong {
  font-size: 1rem;
}

.process-cell span {
  color: #8ca0be;
  font-size: 0.86rem;
}

.detail-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: 24px;
}

.detail-header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 24px;
}

.detail-header h2 {
  margin: 0;
  font-size: 2rem;
  line-height: 1;
  letter-spacing: -0.04em;
}

.detail-port {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 10px 14px;
  border-radius: 999px;
  color: #ffe7cf;
  font-size: 1rem;
  font-weight: 700;
  background: rgba(255, 255, 255, 0.06);
}

.facts {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  margin: 0 0 22px;
}

.fact {
  padding: 14px;
  border-radius: 18px;
  background: rgba(255, 255, 255, 0.04);
}

.fact dt {
  margin-bottom: 8px;
  color: #9fb2cf;
  font-size: 0.82rem;
  text-transform: uppercase;
  letter-spacing: 0.08em;
}

.fact dd {
  margin: 0;
  color: #fff6eb;
  font-size: 1rem;
  font-weight: 700;
}

.binding-section {
  flex: 1;
}

.binding-list {
  display: grid;
  gap: 10px;
  padding: 0;
  margin: 0;
  list-style: none;
}

.binding-list li {
  padding: 13px 14px;
  border-radius: 16px;
  color: #e4ebf5;
  background: rgba(255, 255, 255, 0.04);
  font-family:
    "SF Mono",
    "Roboto Mono",
    monospace;
  font-size: 0.94rem;
}

.action-section {
  padding-top: 22px;
}

.action-note {
  margin: 10px 0 0;
  color: #b2bfd1;
  line-height: 1.6;
}

.empty-state {
  display: grid;
  place-items: center;
  gap: 10px;
  min-height: 100%;
  padding: 48px 24px;
  text-align: center;
}

.empty-title {
  margin: 0;
  color: #fff7eb;
  font-size: 1.3rem;
  font-weight: 700;
}

.empty-body {
  margin: 0;
  max-width: 420px;
  color: #b7c4d6;
  line-height: 1.7;
}

.detail-empty {
  min-height: 560px;
}

@media (max-width: 1080px) {
  .hero,
  .toolbar,
  .toolbar-meta {
    align-items: stretch;
    flex-direction: column;
  }

  .content-grid {
    grid-template-columns: 1fr;
  }

  .detail-card {
    min-height: 0;
  }
}

@media (max-width: 720px) {
  .shell {
    padding: 18px;
  }

  .metric-card {
    min-width: 0;
    flex: 1;
  }

  thead {
    display: none;
  }

  table,
  tbody,
  tr,
  td {
    display: block;
    width: 100%;
  }

  tbody tr {
    padding: 14px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  tbody td {
    padding: 6px 0;
    border-top: 0;
  }

  .facts {
    grid-template-columns: 1fr;
  }
}
</style>
