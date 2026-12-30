/** Saved display settings. Storage can be blocked, so every access is guarded. */
const prefs = {
  get(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // the setting still applies until the page is closed
    }
  },
  flag(key, fallback) {
    const value = this.get(key);
    return value === null ? fallback : value === "1";
  },
};

const prefersReducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const state = {
  view: "projects",
  summary: null,
  projects: [],
  projectStatusFilter: "ALL",
  selectedProjectId: null,
  selectedProjectDetail: null,
  kanbanFilter: "",
  milestoneTrackerFilter: "ALL",
  goals: [],
  allPlans: [],
  calendarYear: 2026,
  calendarMonth: 12,
  calendarProjectFilter: null,
  calendarMilestoneOnly: false,
  calendarData: null,
  selectedDate: "2026-12-31",
  flashDate: null,
  agentOpen: window.innerWidth >= 1240,
  agentBusy: false,
  snowEnabled: prefs.flag("bsh_snow", !prefersReducedMotion),
  sleighEnabled: prefs.flag("bsh_sleigh", !prefersReducedMotion),
  musicEnabled: prefs.flag("bsh_music", true),
  musicVolume: Math.min(100, Math.max(5, Number(prefs.get("bsh_music_volume")) || 35)),
  compactDensity: prefs.get("bsh_density") === "compact",
  authEnabled: false,
  staticDemo: false,
  draggedPlanId: null,
};

const CALENDAR_MONTHS = [
  { year: 2026, month: 12, short: "Dec '26", label: "December 2026" },
  { year: 2027, month: 1, short: "Jan", label: "January 2027" },
  { year: 2027, month: 2, short: "Feb", label: "February 2027" },
  { year: 2027, month: 3, short: "Mar", label: "March 2027" },
  { year: 2027, month: 4, short: "Apr", label: "April 2027" },
  { year: 2027, month: 5, short: "May", label: "May 2027" },
  { year: 2027, month: 6, short: "Jun", label: "June 2027" },
  { year: 2027, month: 7, short: "Jul", label: "July 2027" },
  { year: 2027, month: 8, short: "Aug", label: "August 2027" },
  { year: 2027, month: 9, short: "Sep", label: "September 2027" },
  { year: 2027, month: 10, short: "Oct", label: "October 2027" },
  { year: 2027, month: 11, short: "Nov", label: "November 2027" },
  { year: 2027, month: 12, short: "Dec", label: "December 2027" },
];

const STATUS_LABELS = {
  Active: "Active",
  Planning: "Planning",
  OnHold: "On Hold",
  Completed: "Completed",
};

const PLAN_STATUS_LABELS = {
  Planned: "Planned",
  InProgress: "In Progress",
  Done: "Done",
};

const PRIORITY_LABELS = {
  High: "High",
  Medium: "Medium",
  Low: "Low",
};

const QUARTER_LABELS = {
  0: "Annual",
  1: "Q1 (Jan–Mar)",
  2: "Q2 (Apr–Jun)",
  3: "Q3 (Jul–Sep)",
  4: "Q4 (Oct–Dec)",
};

const DEFAULT_PLAN_CATEGORIES = ["Dev", "Design", "Work", "Study", "Personal"];

let projectDetailReqSeq = 0;
let calendarMonthReqSeq = 0;
let syncSnowfallLoop = () => {};
let syncSleighLoop = () => {};
let syncMusic = () => {};
let lastFocusedBeforeModal = null;
let pendingConfirmResolver = null;

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

function getFocusableElements(container) {
  if (!container) return [];
  const selectors =
    'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  return Array.from(container.querySelectorAll(selectors)).filter(
    (el) => !el.classList.contains("hidden") && el.offsetParent !== null
  );
}

function getTopOpenModal() {
  const auth = $("#auth-overlay");
  if (auth && !auth.classList.contains("hidden")) return auth;
  const openModals = $$(".modal-backdrop:not(.hidden)");
  return openModals.length > 0 ? openModals[openModals.length - 1] : null;
}

function autoResizeTextarea(el) {
  if (!el) return;
  const hasText = Boolean(el.value);
  el.classList.toggle("multiline", hasText);
  el.style.height = "auto";
  if (hasText) {
    el.style.height = `${Math.min(el.scrollHeight, 96)}px`;
  }
}

function setupCommandTextarea(textarea, form) {
  if (!textarea || !form) return;
  textarea.addEventListener("input", () => autoResizeTextarea(textarea));
  textarea.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      if (typeof form.requestSubmit === "function") {
        form.requestSubmit();
      } else {
        form.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
      }
    }
  });
}

async function withSubmitting(target, fn) {
  const btn =
    target instanceof HTMLFormElement
      ? target.querySelector('[type="submit"]')
      : target;
  if (btn && btn.disabled) return;
  const prevText = btn ? btn.textContent : "";
  if (btn) {
    btn.disabled = true;
    btn.setAttribute("aria-busy", "true");
    if (btn.dataset.busyLabel) {
      btn.textContent = btn.dataset.busyLabel;
    }
  }
  try {
    return await fn();
  } finally {
    if (btn && btn.isConnected) {
      btn.disabled = false;
      btn.removeAttribute("aria-busy");
      if (btn.dataset.busyLabel) {
        btn.textContent = prevText;
      }
    }
  }
}

function escapeHtml(str = "") {
  return String(str)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function safeColor(color, fallback = "#38bdf8") {
  return typeof color === "string" && /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(color.trim())
    ? color.trim()
    : fallback;
}

function formatAgentText(text = "") {
  return escapeHtml(text)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/`(.+?)`/g, "<code>$1</code>")
    .replace(/\n/g, "<br/>");
}

function formatTimeShort(isoStr) {
  const d = isoStr ? new Date(isoStr) : new Date();
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

let toastTimer = null;
function showToast(msg, type = "info") {
  const el = $("#toast");
  el.textContent = msg;
  el.classList.remove("hidden", "toast-error", "toast-success");
  if (type === "error") {
    el.classList.add("toast-error");
  } else if (type === "success") {
    el.classList.add("toast-success");
  }
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), type === "error" ? 3600 : 2700);
}

async function apiWithMeta(url, options = {}) {
  if (state.staticDemo && window.BlueHatDemo) {
    return window.BlueHatDemo.handleRequest(url, options);
  }
  const res = await fetch(url, {
    credentials: "same-origin",
    headers: { "Content-Type": "application/json", ...(options.headers || {}) },
    ...options,
  });
  if (res.status === 401) {
    showAuthOverlay();
    throw new Error("Authentication required. Please enter the password to unlock.");
  }
  if (res.status === 204) return { data: null, headers: res.headers };
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.error || "An error occurred while processing the request.");
  }
  return { data, headers: res.headers };
}

async function api(url, options = {}) {
  const { data } = await apiWithMeta(url, options);
  return data;
}

function isWorkspaceLocked() {
  const overlay = $("#auth-overlay");
  return Boolean(overlay && !overlay.classList.contains("hidden"));
}

function clearSensitiveWorkspaceDom() {
  closeAllMenus();
  $$(".modal-backdrop").forEach((m) => m.classList.add("hidden"));
  state.summary = null;
  state.projects = [];
  state.selectedProjectDetail = null;
  state.goals = [];
  state.allPlans = [];
  state.calendarData = null;

  [
    "#project-cards-grid",
    "#kb-planned",
    "#kb-inprogress",
    "#kb-done",
    "#ws-milestones",
    "#ws-goals",
    "#calendar-grid",
    "#day-plan-list",
    "#day-deadlines",
    "#roadmap-container",
    "#ms-tracker-grid",
    "#goals-grid",
    "#agent-messages",
  ].forEach((sel) => {
    const el = $(sel);
    if (el) el.innerHTML = "";
  });

  $("#workspace-content")?.classList.add("hidden");
  $("#workspace-empty")?.classList.remove("hidden");
}

function showAuthOverlay(errorMsg = "") {
  clearSensitiveWorkspaceDom();
  $("#auth-overlay").classList.remove("hidden");
  const errEl = $("#auth-error-msg");
  if (errorMsg) {
    errEl.textContent = errorMsg;
    errEl.classList.remove("hidden");
  } else {
    errEl.classList.add("hidden");
  }
  setTimeout(() => $("#auth-password-input")?.focus(), 40);
}

function hideAuthOverlay() {
  $("#auth-overlay").classList.add("hidden");
  $("#auth-password-input").value = "";
  $("#auth-error-msg").classList.add("hidden");
}

function getProjectById(id) {
  return state.projects.find((p) => p.id === id) || null;
}

function syncContextIndicators() {
  const proj = state.selectedProjectId ? getProjectById(state.selectedProjectId) : null;
  const shortParts = [state.selectedDate];
  if (proj) shortParts.push(proj.code);
  $("#hero-context-pill").textContent = shortParts.join(" · ");

  const fullParts = [state.selectedDate];
  if (proj) fullParts.push(`[${proj.code}] ${proj.name}`);
  $("#agent-context-label").textContent = `Focus: ${fullParts.join(" · ")}`;
}

function closeAllMenus() {
  ["#create-dropdown", "#util-dropdown"].forEach((sel) => $(sel)?.classList.add("hidden"));
  $("#btn-create-menu")?.setAttribute("aria-expanded", "false");
  $("#btn-util-menu")?.setAttribute("aria-expanded", "false");
}

function applyPreferences() {
  document.body.classList.toggle("snow-off", !state.snowEnabled);
  document.body.classList.toggle("density-compact", state.compactDensity);
  const setSwitch = (name, on, detail) => {
    $(`#btn-toggle-${name}`).setAttribute("aria-checked", String(on));
    $(`#${name}-state-label`).textContent = detail;
  };
  setSwitch("sleigh", state.sleighEnabled, state.sleighEnabled ? "Flying past" : "Off");
  setSwitch("snow", state.snowEnabled, state.snowEnabled ? "On" : "Off");
  setSwitch("density", state.compactDensity, state.compactDensity ? "On" : "Off");
  setSwitch("music", state.musicEnabled, state.musicEnabled ? "On" : "Off");
  const quick = $("#btn-music-quick");
  quick.setAttribute("aria-pressed", String(state.musicEnabled));
  quick.title = state.musicEnabled ? "Turn background music off" : "Turn background music on";
  $("#music-volume").value = state.musicVolume;
  $("#music-volume").disabled = !state.musicEnabled;
  $("#music-volume-label").textContent = `${state.musicVolume}%`;
  syncSnowfallLoop();
  syncSleighLoop();
  syncMusic();
}

async function refreshAll() {
  const [summary, projects, goals, allPlans] = await Promise.all([
    api("/api/2027/summary"),
    api("/api/projects"),
    api("/api/goals"),
    api("/api/plans"),
  ]);

  state.summary = summary;
  state.projects = projects;
  state.goals = goals;
  state.allPlans = allPlans;

  if (!state.selectedProjectId && projects.length > 0) {
    state.selectedProjectId = projects[0].id;
  } else if (
    state.selectedProjectId &&
    !projects.some((p) => p.id === state.selectedProjectId)
  ) {
    state.selectedProjectId = projects[0]?.id || null;
  }

  if (
    state.calendarProjectFilter &&
    !projects.some((p) => p.id === state.calendarProjectFilter)
  ) {
    state.calendarProjectFilter = null;
  }

  renderSkyBand();
  renderSummary();
  renderProjectsList();
  await Promise.all([loadSelectedProjectDetail(), loadCalendarMonth()]);
  renderRoadmap();
  renderMilestoneTracker();
  renderGoals();
  syncContextIndicators();
}

/* ==================== OPEN SKY BAND ==================== */
function toDateKey(d) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
    d.getDate()
  ).padStart(2, "0")}`;
}

function renderSkyBand() {
  const now = new Date();
  const today = toDateKey(now);
  $("#sky-date").textContent = now.toLocaleDateString("en-US", {
    weekday: "long",
    month: "long",
    day: "numeric",
    year: "numeric",
  });

  const next = state.allPlans
    .filter((p) => p.is_milestone && p.status !== "Done" && p.date >= today)
    .sort((a, b) => a.date.localeCompare(b.date))[0];
  const when = $("#sky-when");
  when.hidden = !next;
  if (!next) {
    $("#sky-title").textContent = "No milestones ahead";
    return;
  }
  const days = Math.round(
    (new Date(`${next.date}T00:00:00`) - new Date(`${today}T00:00:00`)) / 86400000
  );
  const distance = days === 0 ? "today" : days === 1 ? "tomorrow" : `in ${days} days`;
  $("#sky-title").textContent = next.title;
  when.textContent = `Next milestone, ${distance}`;
  when.dataset.date = next.date;
}

async function jumpToDate(dateStr) {
  state.calendarYear = Number(dateStr.slice(0, 4));
  state.calendarMonth = Number(dateStr.slice(5, 7));
  state.selectedDate = dateStr;
  state.flashDate = dateStr;
  switchView("calendar");
  await loadCalendarMonth();
}

/* ==================== TELEMETRY SUMMARY & PROJECTS ==================== */
function renderSummary() {
  const s = state.summary;
  if (!s) return;

  const projPct =
    s.total_projects > 0 ? Math.round((s.active_projects / s.total_projects) * 100) : 0;
  $("#kpi-projects").textContent = `${s.active_projects} / ${s.total_projects}`;
  $("#kpi-projects-sub").textContent = `${s.completed_projects} completed`;
  $("#kpi-bar-projects").style.width = `${projPct}%`;
  $("#tab-badge-projects").textContent = s.total_projects;

  const msPct =
    s.total_milestones > 0
      ? Math.round((s.done_milestones / s.total_milestones) * 100)
      : 0;
  $("#kpi-milestones").textContent = `${s.done_milestones} / ${s.total_milestones}`;
  $("#kpi-milestones-sub").textContent = `${msPct}% achieved`;
  $("#kpi-bar-milestones").style.width = `${msPct}%`;

  const planPct =
    s.total_plans > 0 ? Math.round((s.done_count / s.total_plans) * 100) : 0;
  $("#kpi-plans").textContent = `${planPct}%`;
  $("#kpi-plans-sub").textContent = `${s.done_count} done · ${s.in_progress_count} active · ${s.planned_count} planned`;
  $("#kpi-bar-plans").style.width = `${planPct}%`;

  const goalPct = Math.min(100, Math.max(0, Math.round(s.avg_goal_progress)));
  $("#kpi-goals").textContent = `${s.avg_goal_progress}%`;
  $("#kpi-goals-sub").textContent = `${s.total_goals} goals tracked`;
  $("#kpi-bar-goals").style.width = `${goalPct}%`;
}

function getAchievementTier(rate) {
  if (rate >= 100) return { label: "Completed", cls: "ach-tier-done" };
  if (rate >= 60) return { label: "On Track", cls: "ach-tier-good" };
  if (rate >= 25) return { label: "In Progress", cls: "ach-tier-mid" };
  return { label: "Planned", cls: "ach-tier-init" };
}

function renderProjectsList() {
  const container = $("#project-cards-grid");
  const filtered =
    state.projectStatusFilter === "ALL"
      ? state.projects
      : state.projects.filter((p) => p.status === state.projectStatusFilter);

  if (filtered.length === 0) {
    container.innerHTML = `<div class="empty-state">No projects match this filter. Click "Create" above or ask Blue Hat to add one.</div>`;
    return;
  }

  const radius = 17;
  const circumference = 2 * Math.PI * radius;

  container.innerHTML = filtered
    .map((p) => {
      const color = safeColor(p.color);
      const selected = p.id === state.selectedProjectId ? "selected" : "";
      const offset = circumference * (1 - p.completion_rate / 100);
      const tier = getAchievementTier(p.completion_rate);
      const projMilestones = state.allPlans.filter(
        (item) => item.project_id === p.id && item.is_milestone
      );
      const gateDots = projMilestones.length
        ? projMilestones
            .map((m) => {
              const cls =
                m.status === "Done"
                  ? "done"
                  : m.status === "InProgress"
                  ? "inprogress"
                  : "";
              return `<span class="gate-dot ${cls}" title="★ ${m.date} ${escapeHtml(
                m.title
              )} (${PLAN_STATUS_LABELS[m.status]})"></span>`;
            })
            .join("")
        : `<span style="font-size:0.7rem;color:#64748b">No milestones</span>`;
      const period =
        p.start_date || p.target_date
          ? `${p.start_date || "TBD"} ~ ${p.target_date || "TBD"}`
          : "Dates TBD";
      const nextMs = p.next_milestone
        ? `<div class="next-milestone-pill">★ Next Milestone · ${p.next_milestone.date} ${escapeHtml(
            p.next_milestone.title
          )}</div>`
        : `<div class="next-milestone-pill">★ All milestones completed</div>`;

      return `
        <article class="project-card ${selected}" data-project-id="${p.id}" tabindex="0" role="button" aria-pressed="${
        selected ? "true" : "false"
      }" aria-label="Select project ${escapeHtml(p.code)} ${escapeHtml(
        p.name
      )}" style="--proj-color:${color}">
          <div class="project-card-head">
            <div class="project-card-badges">
              <span class="code-chip" style="border-color:${color}66;color:${color}">${escapeHtml(p.code)}</span>
              <span class="status-badge status-${p.status}">${
        STATUS_LABELS[p.status] || p.status
      }</span>
              <span class="ach-tier ${tier.cls}">${tier.label}</span>
            </div>
            <div class="ring-wrap" title="Completion rate ${p.completion_rate}%">
              <svg width="44" height="44" viewBox="0 0 44 44">
                <circle class="ring-bg" cx="22" cy="22" r="${radius}"></circle>
                <circle class="ring-fg" cx="22" cy="22" r="${radius}"
                  stroke="${color}"
                  stroke-dasharray="${circumference.toFixed(1)}"
                  stroke-dashoffset="${offset.toFixed(1)}"></circle>
              </svg>
              <span class="ring-label">${p.completion_rate}%</span>
            </div>
          </div>
          <div class="project-card-name">${escapeHtml(p.name)}</div>
          <div class="project-card-desc">${escapeHtml(
            p.description || "No description provided."
          )}</div>
          <div class="project-card-dates">${period}</div>
          <div class="progress-track">
            <div class="progress-fill" style="width:${p.completion_rate}%;background:${color}"></div>
          </div>
          <div class="project-card-footer">
            <span>Tasks ${p.done_count}/${p.total_plans} done</span>
            <span>★ Milestones ${p.done_milestone_count}/${p.milestone_count}</span>
          </div>
          <div class="milestone-gate-row">
            <span style="font-size:0.7rem;color:#94a3b8;font-weight:700">Milestone Gates</span>
            <div class="milestone-gate-dots">${gateDots}</div>
          </div>
          ${nextMs}
        </article>
      `;
    })
    .join("");

  container.querySelectorAll(".project-card").forEach((card) => {
    const activateCard = async () => {
      state.selectedProjectId = card.dataset.projectId;
      renderProjectsList();
      await loadSelectedProjectDetail();
      syncContextIndicators();
    };
    card.addEventListener("click", activateCard);
    card.addEventListener("keydown", async (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        await activateCard();
      }
    });
  });
}

async function loadSelectedProjectDetail() {
  const reqSeq = ++projectDetailReqSeq;
  const targetId = state.selectedProjectId;
  if (!targetId) {
    state.selectedProjectDetail = null;
    $("#workspace-empty").classList.remove("hidden");
    $("#workspace-content").classList.add("hidden");
    return;
  }

  const detail = await api(`/api/projects/${targetId}`);
  if (reqSeq !== projectDetailReqSeq || state.selectedProjectId !== targetId) {
    return;
  }
  state.selectedProjectDetail = detail;
  renderProjectWorkspace();
}

function renderProjectWorkspace() {
  const detail = state.selectedProjectDetail;
  if (!detail) return;

  $("#workspace-empty").classList.add("hidden");
  $("#workspace-content").classList.remove("hidden");

  const p = detail.overview;
  const color = safeColor(p.color);
  $("#ws-color-dot").style.background = color;
  $("#ws-color-dot").style.color = color;
  $("#ws-code").textContent = p.code;
  $("#ws-code").style.borderColor = `${color}66`;
  $("#ws-code").style.color = color;
  $("#ws-name").textContent = p.name;

  const statusEl = $("#ws-status");
  statusEl.textContent = STATUS_LABELS[p.status] || p.status;
  statusEl.className = `status-badge status-${p.status}`;

  $("#ws-description").textContent = p.description || "No project description.";
  $("#ws-meta").innerHTML = `
    <span>Period ${p.start_date || "TBD"} ~ ${p.target_date || "TBD"}</span>
    <span>Tasks ${p.total_plans}</span>
    <span>★ Milestones ${p.done_milestone_count}/${p.milestone_count}</span>
    <span>Linked Goals ${detail.goals.length}</span>
  `;

  $("#ws-progress-text").textContent = `${p.completion_rate}% (${p.done_count}/${p.total_plans})`;
  const fill = $("#ws-progress-fill");
  fill.style.width = `${p.completion_rate}%`;
  fill.style.background = color;

  const q = state.kanbanFilter.trim().toLowerCase();
  const filteredPlans = q
    ? detail.plans.filter(
        (item) =>
          item.title.toLowerCase().includes(q) ||
          (item.note && item.note.toLowerCase().includes(q)) ||
          item.category.toLowerCase().includes(q)
      )
    : detail.plans;

  const planned = filteredPlans.filter((item) => item.status === "Planned");
  const inProgress = filteredPlans.filter((item) => item.status === "InProgress");
  const done = filteredPlans.filter((item) => item.status === "Done");

  $("#kb-count-planned").textContent = planned.length;
  $("#kb-count-inprogress").textContent = inProgress.length;
  $("#kb-count-done").textContent = done.length;

  $("#kb-planned").innerHTML = renderKanbanCards(planned);
  $("#kb-inprogress").innerHTML = renderKanbanCards(inProgress);
  $("#kb-done").innerHTML = renderKanbanCards(done);

  bindPlanCardActions($("#project-workspace"));

  const milestones = detail.plans.filter((item) => item.is_milestone);
  const msContainer = $("#ws-milestones");
  if (milestones.length === 0) {
    msContainer.innerHTML = `<div class="empty-state">No milestones yet. Click "+ Milestone" to add one.</div>`;
  } else {
    msContainer.innerHTML = milestones
      .map(
        (m) => `
      <div class="milestone-item">
        <div>
          <div class="milestone-date">★ ${m.date}</div>
          <div style="font-size:0.84rem;font-weight:750;${
            m.status === "Done" ? "text-decoration:line-through;color:#94a3b8" : ""
          }">${escapeHtml(m.title)}</div>
        </div>
        <button class="mini-btn" data-action="cycle-plan" data-id="${m.id}" data-status="${m.status}">
          ${PLAN_STATUS_LABELS[m.status]}
        </button>
      </div>
    `
      )
      .join("");
    bindPlanCardActions(msContainer);
  }

  const goalsContainer = $("#ws-goals");
  if (detail.goals.length === 0) {
    goalsContainer.innerHTML = `<div class="empty-state">No quarterly goals linked to this project yet.</div>`;
  } else {
    goalsContainer.innerHTML = detail.goals
      .map(
        (g) => `
      <div class="milestone-item" style="flex-direction:column;align-items:stretch;gap:6px">
        <div style="display:flex;justify-content:space-between;align-items:center">
          <span class="quarter-pill">${QUARTER_LABELS[g.quarter]}</span>
          <strong>${g.progress}%</strong>
        </div>
        <div style="font-size:0.84rem;font-weight:750">${escapeHtml(g.title)}</div>
        <div class="progress-track" style="margin-top:0">
          <div class="progress-fill" style="width:${g.progress}%;background:${color}"></div>
        </div>
      </div>
    `
      )
      .join("");
  }
}

function renderKanbanCards(items) {
  if (items.length === 0) {
    return `<div class="empty-state">No tasks in this column</div>`;
  }
  return items
    .map((item) => {
      const moveButtons = [];
      if (item.status !== "Planned") {
        moveButtons.push(
          `<button class="mini-btn" data-action="set-status" data-id="${item.id}" data-next="Planned">Planned</button>`
        );
      }
      if (item.status !== "InProgress") {
        moveButtons.push(
          `<button class="mini-btn" data-action="set-status" data-id="${item.id}" data-next="InProgress">In Progress</button>`
        );
      }
      if (item.status !== "Done") {
        moveButtons.push(
          `<button class="mini-btn accent" data-action="set-status" data-id="${item.id}" data-next="Done">Done ✓</button>`
        );
      }

      return `
        <div class="task-card ${item.is_milestone ? "milestone-card" : ""} ${
        item.status === "Done" ? "done-card" : ""
      }" draggable="true" data-drag-plan-id="${item.id}" data-current-status="${item.status}">
          <div class="task-card-top">
            <span style="color:#94a3b8;font-weight:700"><span class="drag-grip" title="Drag to move status">⋮⋮</span>${item.date}</span>
            <span class="tag tag-${item.priority}">${
        PRIORITY_LABELS[item.priority] || item.priority
      }</span>
          </div>
          <div class="task-title">${item.is_milestone ? "★ " : ""}${escapeHtml(
        item.title
      )}</div>
          ${item.note ? `<div class="task-note">${escapeHtml(item.note)}</div>` : ""}
          <div class="task-tags">
            ${item.is_milestone ? `<span class="tag tag-milestone">★ Milestone</span>` : ""}
            <span class="tag">${escapeHtml(item.category)}</span>
          </div>
          <div class="task-actions">
            <div class="task-move-group">${moveButtons.join("")}</div>
            <div class="task-edit-group">
              <button class="mini-btn" data-action="edit-plan" data-id="${item.id}">Edit</button>
              <button class="mini-btn danger" data-action="delete-plan" data-id="${item.id}">Delete</button>
            </div>
          </div>
        </div>
      `;
    })
    .join("");
}

function bindPlanCardActions(root) {
  root.querySelectorAll('[data-action="set-status"]').forEach((btn) => {
    btn.addEventListener("click", () =>
      withSubmitting(btn, async () => {
        try {
          await api(`/api/plans/${btn.dataset.id}/status`, {
            method: "PATCH",
            body: JSON.stringify({ status: btn.dataset.next }),
          });
          showToast("Task status updated.", "success");
          await refreshAll();
        } catch (err) {
          showToast(err.message, "error");
        }
      })
    );
  });

  root.querySelectorAll('[data-action="cycle-plan"]').forEach((btn) => {
    btn.addEventListener("click", () =>
      withSubmitting(btn, async () => {
        try {
          const order = ["Planned", "InProgress", "Done"];
          const next = order[(order.indexOf(btn.dataset.status) + 1) % order.length];
          await api(`/api/plans/${btn.dataset.id}/status`, {
            method: "PATCH",
            body: JSON.stringify({ status: next }),
          });
          showToast(`Status changed to ${PLAN_STATUS_LABELS[next]}`, "success");
          await refreshAll();
        } catch (err) {
          showToast(err.message, "error");
        }
      })
    );
  });

  root.querySelectorAll('[data-action="edit-plan"]').forEach((btn) => {
    btn.addEventListener("click", () => {
      const plan = state.allPlans.find((x) => x.id === btn.dataset.id);
      if (plan) openPlanModal(plan);
    });
  });

  root.querySelectorAll('[data-action="delete-plan"]').forEach((btn) => {
    btn.addEventListener("click", async () => {
      const plan = state.allPlans.find((x) => x.id === btn.dataset.id);
      const ok = await confirmAction({
        title: "Delete Task",
        message: plan
          ? `Delete "${plan.title}"? This action cannot be undone.`
          : "Delete this task/plan? This action cannot be undone.",
        confirmLabel: "Delete Task",
      });
      if (!ok) return;
      await withSubmitting(btn, async () => {
        try {
          await api(`/api/plans/${btn.dataset.id}`, { method: "DELETE" });
          showToast("Task deleted.", "success");
          await refreshAll();
        } catch (err) {
          showToast(err.message, "error");
        }
      });
    });
  });

  root.querySelectorAll("[data-drag-plan-id]").forEach((card) => {
    card.addEventListener("dragstart", (e) => {
      state.draggedPlanId = card.dataset.dragPlanId;
      card.classList.add("dragging");
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", card.dataset.dragPlanId);
    });
    card.addEventListener("dragend", () => {
      card.classList.remove("dragging");
      state.draggedPlanId = null;
      $$(".kanban-col.drag-over").forEach((col) => col.classList.remove("drag-over"));
    });
  });
}

function initKanbanDropZones() {
  $$(".kanban-col[data-drop-status]").forEach((col) => {
    col.addEventListener("dragover", (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
      col.classList.add("drag-over");
    });
    col.addEventListener("dragleave", (e) => {
      if (!col.contains(e.relatedTarget)) {
        col.classList.remove("drag-over");
      }
    });
    col.addEventListener("drop", async (e) => {
      e.preventDefault();
      col.classList.remove("drag-over");
      const planId = e.dataTransfer.getData("text/plain") || state.draggedPlanId;
      const targetStatus = col.dataset.dropStatus;
      if (!planId || !targetStatus) return;

      const existing = state.allPlans.find((p) => p.id === planId);
      if (existing && existing.status === targetStatus) return;

      try {
        await api(`/api/plans/${planId}/status`, {
          method: "PATCH",
          body: JSON.stringify({ status: targetStatus }),
        });
        showToast(`Moved to ${PLAN_STATUS_LABELS[targetStatus]}`, "success");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });
}

/* ==================== CALENDAR VIEW ==================== */
function getCalendarMonthIndex(year, month) {
  const idx = CALENDAR_MONTHS.findIndex((m) => m.year === year && m.month === month);
  return idx >= 0 ? idx : 0;
}

async function stepCalendarMonth(delta) {
  const curIdx = getCalendarMonthIndex(state.calendarYear, state.calendarMonth);
  const nextIdx = (curIdx + delta + CALENDAR_MONTHS.length) % CALENDAR_MONTHS.length;
  const next = CALENDAR_MONTHS[nextIdx];
  state.calendarYear = next.year;
  state.calendarMonth = next.month;
  state.selectedDate = `${next.year}-${String(next.month).padStart(2, "0")}-${
    next.year === 2026 ? "30" : "01"
  }`;
  await loadCalendarMonth();
}

async function loadCalendarMonth() {
  const reqSeq = ++calendarMonthReqSeq;
  const targetYear = state.calendarYear;
  const targetMonth = state.calendarMonth;
  const params = new URLSearchParams();
  if (state.calendarProjectFilter) {
    params.set("project_id", state.calendarProjectFilter);
  }
  if (state.calendarMilestoneOnly) {
    params.set("milestone_only", "true");
  }
  const qs = params.toString() ? `?${params.toString()}` : "";
  const data = await api(`/api/calendar/${targetYear}/${targetMonth}${qs}`);
  if (
    reqSeq !== calendarMonthReqSeq ||
    state.calendarYear !== targetYear ||
    state.calendarMonth !== targetMonth
  ) {
    return;
  }
  state.calendarData = data;
  $("#cal-milestone-only").checked = state.calendarMilestoneOnly;
  renderCalendarToolbar();
  renderCalendarGrid();
  renderDayPanel();
  syncContextIndicators();
}

function renderCalendarToolbar() {
  const filterWrap = $("#cal-project-filters");
  const chips = [
    `<button class="proj-filter-chip ${
      state.calendarProjectFilter === null ? "active" : ""
    }" data-pid="">All Projects</button>`,
    ...state.projects.map((p) => {
      const color = safeColor(p.color);
      return `
      <button class="proj-filter-chip ${
        state.calendarProjectFilter === p.id ? "active" : ""
      }" data-pid="${p.id}">
        <span class="dot-sm" style="background:${color}"></span>
        <span>[${escapeHtml(p.code)}] ${escapeHtml(p.name)}</span>
      </button>
    `;
    }),
  ];
  filterWrap.innerHTML = chips.join("");
  filterWrap.querySelectorAll(".proj-filter-chip").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.calendarProjectFilter = btn.dataset.pid || null;
      await loadCalendarMonth();
    });
  });

  const strip = $("#month-strip");
  const hasFilter = Boolean(state.calendarProjectFilter || state.calendarMilestoneOnly);
  const summaryCounts = state.summary?.monthly_counts || [];
  strip.innerHTML = CALENDAR_MONTHS.map((entry) => {
    const { year: y, month: m, short: shortLabel, label: fullLabel } = entry;
    let mc;
    if (hasFilter) {
      const mPrefix = `${y}-${String(m).padStart(2, "0")}-`;
      const filteredMonthPlans = state.allPlans.filter(
        (p) =>
          p.date.startsWith(mPrefix) &&
          (!state.calendarProjectFilter || p.project_id === state.calendarProjectFilter) &&
          (!state.calendarMilestoneOnly || p.is_milestone)
      );
      mc = {
        total: filteredMonthPlans.length,
        done: filteredMonthPlans.filter((p) => p.status === "Done").length,
        milestones: filteredMonthPlans.filter((p) => p.is_milestone).length,
      };
    } else if (y === 2026 && m === 12) {
      mc = state.summary?.dec_2026 || { total: 0, done: 0, milestones: 0 };
    } else {
      mc = summaryCounts.find((x) => x.month === m) || {
        total: 0,
        done: 0,
        milestones: 0,
      };
    }
    const pct = mc.total > 0 ? Math.round((mc.done / mc.total) * 100) : 0;
    const isActive = y === state.calendarYear && m === state.calendarMonth;
    return `
      <button class="month-btn ${isActive ? "active" : ""}" data-year="${y}" data-month="${m}" title="${fullLabel}: ${mc.done}/${mc.total} done (${pct}%)">
        <span>${shortLabel}</span>
        <span class="month-mini-count">${mc.total > 0 ? `${mc.done}/${mc.total}` : "·"}${
      mc.milestones > 0 ? ` ★${mc.milestones}` : ""
    }</span>
        <div class="month-ach-track"><span style="width:${pct}%"></span></div>
      </button>
    `;
  }).join("");

  strip.querySelectorAll(".month-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.calendarYear = Number(btn.dataset.year);
      state.calendarMonth = Number(btn.dataset.month);
      state.selectedDate = `${state.calendarYear}-${String(state.calendarMonth).padStart(
        2,
        "0"
      )}-${state.calendarYear === 2026 ? "30" : "01"}`;
      await loadCalendarMonth();
    });
  });
}

function renderCalendarGrid() {
  const data = state.calendarData;
  if (!data) return;

  const monthInfo =
    CALENDAR_MONTHS.find((x) => x.year === data.year && x.month === data.month) || {
      label: `${data.year}-${String(data.month).padStart(2, "0")}`,
    };
  $("#cal-month-title").textContent = monthInfo.label;
  const monthDone = data.plans.filter((p) => p.status === "Done").length;
  const monthTotal = data.plans.length;
  const monthPct = monthTotal > 0 ? Math.round((monthDone / monthTotal) * 100) : 0;
  const monthMsTotal = data.plans.filter((p) => p.is_milestone).length;
  const monthMsDone = data.plans.filter((p) => p.is_milestone && p.status === "Done").length;

  $("#cal-month-summary").textContent = `${monthDone}/${monthTotal} done (${monthPct}%)`;
  $("#cal-ach-label").textContent = `${monthInfo.label} Achievement`;
  $("#cal-ach-pct").textContent = `${monthPct}%`;
  $("#cal-ach-counts").textContent = `Tasks ${monthDone}/${monthTotal} · ★ Milestones ${monthMsDone}/${monthMsTotal}`;
  $("#cal-ach-fill").style.width = `${monthPct}%`;

  const holidayMap = new Map(data.holidays.map((h) => [h.date, h]));
  const plansByDate = new Map();
  for (const plan of data.plans) {
    if (!plansByDate.has(plan.date)) plansByDate.set(plan.date, []);
    plansByDate.get(plan.date).push(plan);
  }

  const deadlinesByDate = new Map();
  for (const proj of state.projects) {
    if (
      state.calendarProjectFilter &&
      proj.id !== state.calendarProjectFilter
    ) {
      continue;
    }
    if (proj.target_date) {
      const y = Number(proj.target_date.slice(0, 4));
      const m = Number(proj.target_date.slice(5, 7));
      if (y === data.year && m === data.month) {
        if (!deadlinesByDate.has(proj.target_date)) {
          deadlinesByDate.set(proj.target_date, []);
        }
        deadlinesByDate.get(proj.target_date).push(proj);
      }
    }
  }

  const cells = [];
  for (let i = 0; i < data.first_weekday; i++) {
    cells.push(`<div class="cal-cell empty"></div>`);
  }

  for (let day = 1; day <= data.days_in_month; day++) {
    const dateStr = `${data.year}-${String(data.month).padStart(2, "0")}-${String(
      day
    ).padStart(2, "0")}`;
    const weekday = (data.first_weekday + day - 1) % 7;
    const isWeekend = weekday === 0 || weekday === 6;
    const holiday = holidayMap.get(dateStr);
    const dayPlans = plansByDate.get(dateStr) || [];
    const dayDeadlines = deadlinesByDate.get(dateStr) || [];

    const dayClass = holiday
      ? "holiday"
      : weekday === 0
      ? "sun"
      : weekday === 6
      ? "sat"
      : "";

    const chips = [];
    const mobileDots = [];
    if (holiday) {
      mobileDots.push(
        `<span class="cal-mobile-dot holiday-dot" title="${escapeHtml(holiday.name)}"></span>`
      );
    }
    for (const dp of dayDeadlines) {
      chips.push(
        `<div class="cal-chip deadline">[${escapeHtml(dp.code)}] Due</div>`
      );
      mobileDots.push(`<span class="cal-mobile-dot" style="background:#fb7185"></span>`);
    }

    const visiblePlans = dayPlans.slice(0, Math.max(0, (holiday ? 2 : 3) - chips.length));
    for (const item of visiblePlans) {
      const proj = item.project_id ? getProjectById(item.project_id) : null;
      const color = safeColor(proj ? proj.color : "#38bdf8");
      const prefix = proj ? `[${proj.code}] ` : "";
      const star = item.is_milestone ? "★ " : "";
      chips.push(
        `<div class="cal-chip ${item.status === "Done" ? "done" : ""}" style="--chip-color:${color}">${star}${escapeHtml(
          prefix + item.title
        )}</div>`
      );
    }

    for (const item of dayPlans.slice(0, 4)) {
      const proj = item.project_id ? getProjectById(item.project_id) : null;
      const color = safeColor(proj ? proj.color : "#38bdf8");
      mobileDots.push(`<span class="cal-mobile-dot" style="background:${color}"></span>`);
    }

    const hiddenCount = dayPlans.length + dayDeadlines.length - chips.length;
    if (hiddenCount > 0) {
      chips.push(`<div class="cal-more">+${hiddenCount} more</div>`);
    }

    const dayDone = dayPlans.filter((p) => p.status === "Done").length;
    const dayTotal = dayPlans.length;
    const dayPct = dayTotal > 0 ? Math.round((dayDone / dayTotal) * 100) : 0;
    const dayFullyAchieved = dayTotal > 0 && dayDone === dayTotal;
    const achPill =
      dayTotal > 0
        ? `<span class="cal-day-ach-pill ${
            dayFullyAchieved ? "full" : dayDone > 0 ? "partial" : ""
          }">${dayDone}/${dayTotal}${dayFullyAchieved ? " ✓" : ""}</span>`
        : "";

    const flashClass = state.flashDate === dateStr ? "agent-flash" : "";
    const isSelected = dateStr === state.selectedDate;
    const cellLabel = [
      dateStr,
      holiday ? holiday.name : null,
      `${dayPlans.length} task${dayPlans.length === 1 ? "" : "s"}`,
    ]
      .filter(Boolean)
      .join(", ");
    const isHackmasDay = dateStr === "2026-12-30" || dateStr === "2026-12-31";
    cells.push(`
      <div class="cal-cell ${isWeekend ? "weekend-cell" : ""} ${
      holiday ? "holiday-cell" : ""
    } ${isHackmasDay ? "hackmas-day" : ""} ${
      dayFullyAchieved ? "day-achieved" : ""
    } ${isSelected ? "selected" : ""} ${flashClass}" data-date="${dateStr}" tabindex="0" role="button" aria-pressed="${
      isSelected ? "true" : "false"
    }" aria-label="${escapeHtml(cellLabel)}">
        <div class="cal-cell-head">
          <div style="display:flex;align-items:center;gap:4px;min-width:0">
            <span class="cal-day-num ${dayClass}">${day}</span>
            ${achPill}
          </div>
          <button type="button" class="cal-quick-add" data-quick-add-date="${dateStr}" title="Quick add on ${dateStr}">+</button>
        </div>
        ${
          holiday
            ? `<span class="cal-holiday-label" title="${escapeHtml(holiday.name)}">${escapeHtml(
                holiday.name
              )}</span>`
            : ""
        }
        ${chips.join("")}
        ${mobileDots.length > 0 ? `<div class="cal-mobile-dots">${mobileDots.join("")}</div>` : ""}
        ${
          dayTotal > 0
            ? `<div class="cal-cell-ach-bar" title="Done ${dayDone}/${dayTotal} (${dayPct}%)"><span style="width:${dayPct}%"></span></div>`
            : ""
        }
      </div>
    `);
  }

  state.flashDate = null;

  const grid = $("#calendar-grid");
  grid.innerHTML = cells.join("");

  grid.querySelectorAll("[data-quick-add-date]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      state.selectedDate = btn.dataset.quickAddDate;
      openPlanModal(null, {
        date: state.selectedDate,
        projectId: state.calendarProjectFilter || "",
      });
    });
  });

  grid.querySelectorAll(".cal-cell[data-date]").forEach((cell) => {
    const selectCell = () => {
      state.selectedDate = cell.dataset.date;
      renderCalendarGrid();
      renderDayPanel();
      syncContextIndicators();
    };
    cell.addEventListener("click", selectCell);
    cell.addEventListener("keydown", (e) => {
      if (e.target !== cell) return;
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        const dateStr = cell.dataset.date;
        selectCell();
        const nextCell = grid.querySelector(`.cal-cell[data-date="${dateStr}"]`);
        nextCell?.focus();
      }
    });
    cell.addEventListener("dblclick", () => {
      state.selectedDate = cell.dataset.date;
      openPlanModal(null, {
        date: state.selectedDate,
        projectId: state.calendarProjectFilter || "",
      });
    });
  });
}

function renderDayPanel() {
  const data = state.calendarData;
  if (!data) return;

  $("#day-panel-date").textContent = state.selectedDate;
  const holiday = data.holidays.find((h) => h.date === state.selectedDate);
  $("#day-panel-holiday").textContent = holiday
    ? `Holiday · ${holiday.name}${holiday.is_substitute ? " (Substitute)" : ""}`
    : "";

  const deadlines = state.projects.filter(
    (p) => p.target_date === state.selectedDate
  );
  $("#day-deadlines").innerHTML = deadlines
    .map(
      (p) =>
        `<div class="deadline-banner">Project Due · [${escapeHtml(
          p.code
        )}] ${escapeHtml(p.name)}</div>`
    )
    .join("");

  const dayPlans = data.plans.filter((p) => p.date === state.selectedDate);
  const mobileDateEl = $("#cal-mobile-date");
  const mobileMetaEl = $("#cal-mobile-meta");
  if (mobileDateEl && mobileMetaEl) {
    mobileDateEl.textContent = state.selectedDate;
    const summaryParts = [`${dayPlans.length} task${dayPlans.length === 1 ? "" : "s"}`];
    if (holiday) summaryParts.unshift(holiday.name);
    mobileMetaEl.textContent = summaryParts.join(" · ");
  }

  const listEl = $("#day-plan-list");
  if (dayPlans.length === 0) {
    listEl.innerHTML = `<div class="empty-state">No tasks scheduled.<br/>Double-click a day or click "+ Add" to create one.</div>`;
    return;
  }

  listEl.innerHTML = dayPlans
    .map((item) => {
      const proj = item.project_id ? getProjectById(item.project_id) : null;
      const color = proj ? safeColor(proj.color) : "#38bdf8";
      return `
        <div class="task-card ${item.is_milestone ? "milestone-card" : ""} ${
        item.status === "Done" ? "done-card" : ""
      }">
          <div class="task-card-top">
            ${
              proj
                ? `<span class="code-chip" style="border-color:${color}66;color:${color}">${escapeHtml(proj.code)}</span>`
                : `<span class="tag">General</span>`
            }
            <button class="mini-btn" data-action="cycle-plan" data-id="${item.id}" data-status="${
        item.status
      }">${PLAN_STATUS_LABELS[item.status]}</button>
          </div>
          <div class="task-title">${item.is_milestone ? "★ " : ""}${escapeHtml(
        item.title
      )}</div>
          ${item.note ? `<div class="task-note">${escapeHtml(item.note)}</div>` : ""}
          <div class="task-tags">
            ${item.is_milestone ? `<span class="tag tag-milestone">★ Milestone</span>` : ""}
            <span class="tag">${escapeHtml(item.category)}</span>
            <span class="tag tag-${item.priority}">${
        PRIORITY_LABELS[item.priority]
      }</span>
          </div>
          <div class="task-actions">
            <span style="font-size:0.72rem;color:#94a3b8">${
              proj ? escapeHtml(proj.name) : "Unassigned"
            }</span>
            <div class="task-edit-group">
              <button class="mini-btn" data-action="edit-plan" data-id="${item.id}">Edit</button>
              <button class="mini-btn danger" data-action="delete-plan" data-id="${item.id}">Delete</button>
            </div>
          </div>
        </div>
      `;
    })
    .join("");

  bindPlanCardActions(listEl);
}

/* ==================== ROADMAP & GOALS ==================== */
function dateToYearPercent(dateStr) {
  if (!dateStr) return null;
  const [y, m, d] = dateStr.split("-").map(Number);
  if (!y || !m || !d) return null;
  const idx = CALENDAR_MONTHS.findIndex((entry) => entry.year === y && entry.month === m);
  if (idx < 0) return null;
  const daysInMonth = new Date(y, m, 0).getDate() || 30;
  const pct = ((idx + (d - 1) / daysInMonth) / CALENDAR_MONTHS.length) * 100;
  return Math.max(0, Math.min(100, pct));
}

function renderRoadmap() {
  const container = $("#roadmap-container");
  if (state.projects.length === 0) {
    container.innerHTML = `<div class="empty-state">No projects found.</div>`;
    return;
  }

  const monthsHeader = CALENDAR_MONTHS.map((m) => `<div>${m.short}</div>`).join("");
  const rows = state.projects
    .map((p) => {
      const color = safeColor(p.color);
      const startPct = dateToYearPercent(p.start_date) ?? 0;
      const endPct = dateToYearPercent(p.target_date) ?? 100;
      const width = Math.min(100, Math.max(4, Math.abs(endPct - startPct)));
      const left = Math.min(Math.min(startPct, endPct), 100 - width);

      const projectMilestones = state.allPlans.filter(
        (item) => item.project_id === p.id && item.is_milestone
      );
      const dots = projectMilestones
        .map((m) => {
          const pct = dateToYearPercent(m.date);
          if (pct === null) return "";
          const doneCls = m.status === "Done" ? "ms-done" : "";
          const label = `${m.date} ${m.title} (${PLAN_STATUS_LABELS[m.status]})`;
          return `<button type="button" class="roadmap-milestone-dot ${doneCls}" style="left:${pct}%" data-jump-date="${
            m.date
          }" title="★ ${escapeHtml(label)}" aria-label="Milestone ${escapeHtml(label)}"></button>`;
        })
        .join("");

      return `
        <div class="roadmap-row">
          <button type="button" class="roadmap-row-label" data-jump-project="${p.id}">
            <strong><span style="color:${color}">[${escapeHtml(
        p.code
      )}]</span> ${escapeHtml(p.name)}</strong>
            <span>${p.start_date || "TBD"} ~ ${p.target_date || "TBD"} · ${p.completion_rate}% (${
        p.done_count
      }/${p.total_plans})</span>
          </button>
          <div class="roadmap-track">
            <div class="roadmap-bar" style="left:${left}%;width:${width}%;--bar-color:${color}">
              <div class="roadmap-bar-fill" style="width:${p.completion_rate}%"></div>
            </div>
            ${dots}
          </div>
        </div>
      `;
    })
    .join("");

  container.innerHTML = `
    <div class="roadmap-table">
      <div class="roadmap-quarters-head">
        <div>Timeline</div>
        <div class="q-band hackmas-band">hack-mas</div>
        <div class="q-band">Q1 · Jan–Mar</div>
        <div class="q-band">Q2 · Apr–Jun</div>
        <div class="q-band">Q3 · Jul–Sep</div>
        <div class="q-band">Q4 · Oct–Dec</div>
      </div>
      <div class="roadmap-months-head">
        <div>Project</div>
        ${monthsHeader}
      </div>
      ${rows}
    </div>
  `;

  container.querySelectorAll("[data-jump-project]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.selectedProjectId = el.dataset.jumpProject;
      switchView("projects");
      renderProjectsList();
      await loadSelectedProjectDetail();
      syncContextIndicators();
    });
  });

  container.querySelectorAll("[data-jump-date]").forEach((el) => {
    el.addEventListener("click", async () => {
      await jumpToDate(el.dataset.jumpDate);
    });
  });
}

function renderMilestoneTracker() {
  const milestones = state.allPlans.filter((p) => p.is_milestone);
  const doneCount = milestones.filter((m) => m.status === "Done").length;
  const pct = milestones.length > 0 ? Math.round((doneCount / milestones.length) * 100) : 0;

  $("#ms-tracker-summary").textContent = `${doneCount} of ${milestones.length} key milestones achieved (${pct}%)`;
  $("#ms-tracker-fill").style.width = `${pct}%`;

  const filtered =
    state.milestoneTrackerFilter === "Done"
      ? milestones.filter((m) => m.status === "Done")
      : state.milestoneTrackerFilter === "Remaining"
      ? milestones.filter((m) => m.status !== "Done")
      : milestones;

  const grid = $("#ms-tracker-grid");
  if (filtered.length === 0) {
    grid.innerHTML = `<div class="empty-state">No milestones match this filter.</div>`;
    return;
  }

  grid.innerHTML = filtered
    .map((m) => {
      const proj = m.project_id ? getProjectById(m.project_id) : null;
      const color = proj ? safeColor(proj.color) : "#fbbf24";
      const achieved = m.status === "Done";
      return `
        <article class="ms-tracker-card ${achieved ? "ms-achieved" : ""}" style="--ms-color:${color}">
          <div class="ms-tracker-top">
            <div style="display:flex;align-items:center;gap:6px">
              <span class="milestone-date">★ ${m.date}</span>
              ${
                proj
                  ? `<span class="code-chip" style="border-color:${color}66;color:${color}">${escapeHtml(
                      proj.code
                    )}</span>`
                  : ""
              }
            </div>
            <span class="ach-tier ${achieved ? "ach-tier-done" : "ach-tier-init"}">${
        achieved ? "Achieved ✓" : PLAN_STATUS_LABELS[m.status]
      }</span>
          </div>
          <div class="ms-tracker-title">${escapeHtml(m.title)}</div>
          ${m.note ? `<div class="task-note">${escapeHtml(m.note)}</div>` : ""}
          <div class="ms-tracker-foot">
            <button class="mini-btn" data-ms-jump="${m.date}">View Date</button>
            <button class="mini-btn ${achieved ? "" : "accent"}" data-ms-toggle="${m.id}" data-ms-next="${
        achieved ? "Planned" : "Done"
      }">${achieved ? "Reopen" : "Mark Done ✓"}</button>
          </div>
        </article>
      `;
    })
    .join("");

  grid.querySelectorAll("[data-ms-jump]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await jumpToDate(btn.dataset.msJump);
    });
  });

  grid.querySelectorAll("[data-ms-toggle]").forEach((btn) => {
    btn.addEventListener("click", () =>
      withSubmitting(btn, async () => {
        try {
          await api(`/api/plans/${btn.dataset.msToggle}/status`, {
            method: "PATCH",
            body: JSON.stringify({ status: btn.dataset.msNext }),
          });
          showToast(
            btn.dataset.msNext === "Done"
              ? "★ Milestone marked as done!"
              : "Milestone reopened as Planned.",
            "success"
          );
          await refreshAll();
        } catch (err) {
          showToast(err.message, "error");
        }
      })
    );
  });
}

function renderGoals() {
  const container = $("#goals-grid");
  if (state.goals.length === 0) {
    container.innerHTML = `<div class="empty-state">No goals yet. Click "+ New Goal" to get started.</div>`;
    return;
  }

  container.innerHTML = state.goals
    .map((g) => {
      const proj = g.project_id ? getProjectById(g.project_id) : null;
      const color = proj ? safeColor(proj.color) : "#38bdf8";
      return `
        <article class="goal-card">
          <div class="goal-card-head">
            <div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap">
              <span class="quarter-pill">${QUARTER_LABELS[g.quarter]}</span>
              ${
                proj
                  ? `<span class="code-chip" style="border-color:${color}66;color:${color}">${escapeHtml(proj.code)}</span>`
                  : ""
              }
            </div>
            <div style="display:flex;gap:5px">
              <button class="mini-btn" data-edit-goal="${g.id}">Edit</button>
              <button class="mini-btn danger" data-delete-goal="${g.id}">Delete</button>
            </div>
          </div>
          <div style="font-size:0.93rem;font-weight:800">${escapeHtml(g.title)}</div>
          ${
            g.note
              ? `<div style="font-size:0.77rem;color:#94a3b8">${escapeHtml(g.note)}</div>`
              : ""
          }
          <div class="goal-slider-row">
            <input type="range" min="0" max="100" step="1" value="${g.progress}" data-goal-slider="${
        g.id
      }" />
            <strong style="min-width:42px;text-align:right" id="goal-val-${g.id}">${
        g.progress
      }%</strong>
          </div>
        </article>
      `;
    })
    .join("");

  container.querySelectorAll("[data-goal-slider]").forEach((slider) => {
    slider.addEventListener("input", () => {
      const valEl = $(`#goal-val-${slider.dataset.goalSlider}`);
      if (valEl) valEl.textContent = `${slider.value}%`;
    });
    slider.addEventListener("change", async () => {
      try {
        await api(`/api/goals/${slider.dataset.goalSlider}`, {
          method: "PUT",
          body: JSON.stringify({ progress: Number(slider.value) }),
        });
        showToast(`Goal progress saved: ${slider.value}%`, "success");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });

  container.querySelectorAll("[data-edit-goal]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const goal = state.goals.find((x) => x.id === btn.dataset.editGoal);
      if (goal) openGoalModal(goal);
    });
  });

  container.querySelectorAll("[data-delete-goal]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const goal = state.goals.find((x) => x.id === btn.dataset.deleteGoal);
      const ok = await confirmAction({
        title: "Delete Goal",
        message: goal
          ? `Delete goal "${goal.title}"? This action cannot be undone.`
          : "Delete this goal? This action cannot be undone.",
        confirmLabel: "Delete Goal",
      });
      if (!ok) return;
      await withSubmitting(btn, async () => {
        try {
          await api(`/api/goals/${btn.dataset.deleteGoal}`, { method: "DELETE" });
          showToast("Goal deleted.", "success");
          await refreshAll();
        } catch (err) {
          showToast(err.message, "error");
        }
      });
    });
  });
}

/* ==================== BLUE HAT AGENT ==================== */
function setAgentOpen(open) {
  state.agentOpen = open;
  document.body.classList.toggle("agent-open", open);
}

function appendAgentMessage(role, htmlText, cards = [], meta = {}) {
  const log = $("#agent-messages");
  const row = document.createElement("div");
  row.className = `msg-row ${role}`;

  const timeStr = formatTimeShort(meta.createdAt);
  if (timeStr || meta.mutated) {
    const metaEl = document.createElement("div");
    metaEl.className = "msg-meta";
    metaEl.innerHTML = `${
      meta.mutated ? `<span class="msg-mutated-badge">Saved ✓</span>` : ""
    }${timeStr ? `<span>${timeStr}</span>` : ""}`;
    row.appendChild(metaEl);
  }

  const bubble = document.createElement("div");
  bubble.className = "msg-bubble";
  bubble.innerHTML = role === "user" ? escapeHtml(htmlText) : formatAgentText(htmlText);
  row.appendChild(bubble);

  if (cards && cards.length > 0) {
    const stack = document.createElement("div");
    stack.className = "agent-cards-stack";
    for (const c of cards) {
      const cardBtn = document.createElement("button");
      cardBtn.type = "button";
      cardBtn.className = "agent-card";
      const accent = safeColor(c.color);
      cardBtn.style.setProperty("--card-accent", accent);
      cardBtn.innerHTML = `
        <div class="agent-card-top">
          <span class="agent-card-title">${escapeHtml(c.title)}</span>
          ${c.badge ? `<span class="agent-card-badge">${escapeHtml(c.badge)}</span>` : ""}
        </div>
        ${c.subtitle ? `<div class="agent-card-sub">${escapeHtml(c.subtitle)}</div>` : ""}
        ${
          typeof c.progress === "number"
            ? `<div class="progress-track" style="margin-top:4px"><div class="progress-fill" style="width:${c.progress}%;background:${accent}"></div></div>`
            : ""
        }
      `;
      cardBtn.addEventListener("click", async () => {
        if (c.prompt_action) {
          await sendAgentPrompt(c.prompt_action);
        } else if (c.date && c.kind !== "project") {
          await jumpToDate(c.date);
          if (window.innerWidth < 1240) setAgentOpen(false);
        } else if (c.project_id) {
          state.selectedProjectId = c.project_id;
          switchView("projects");
          renderProjectsList();
          await loadSelectedProjectDetail();
          syncContextIndicators();
          if (window.innerWidth < 1240) setAgentOpen(false);
        }
      });
      stack.appendChild(cardBtn);
    }
    row.appendChild(stack);
  }

  log.appendChild(row);
  log.scrollTop = log.scrollHeight;
  return row;
}

function renderAgentSuggestions(suggestions = []) {
  const wrap = $("#agent-suggestions");
  const list =
    suggestions.length > 0
      ? suggestions
      : [
          "Add milestone Final Review for BSH on March 15",
          "Show February holidays",
          "Recommend free weekdays in January",
          "Briefing on all projects",
        ];

  wrap.innerHTML = list
    .map(
      (s) =>
        `<button type="button" class="quick-chip" data-agent-suggest="${escapeHtml(
          s
        )}">${escapeHtml(s)}</button>`
    )
    .join("");

  wrap.querySelectorAll("[data-agent-suggest]").forEach((btn) => {
    btn.addEventListener("click", () => sendAgentPrompt(btn.dataset.agentSuggest));
  });
}

function stageAgentActionState(actions = []) {
  for (const act of actions) {
    if (act.type === "SwitchView") {
      switchView(act.view);
    } else if (act.type === "FocusProject") {
      state.selectedProjectId = act.project_id;
    } else if (act.type === "FocusDate") {
      state.calendarYear = act.year || Number(act.date.slice(0, 4)) || 2027;
      state.calendarMonth = act.month;
      state.selectedDate = act.date;
      state.flashDate = act.date;
      if (act.project_id !== undefined) {
        state.calendarProjectFilter = act.project_id;
      }
    } else if (act.type === "FocusMonth") {
      state.calendarYear = act.year || 2027;
      state.calendarMonth = act.month;
      const prefix = `${state.calendarYear}-${String(act.month).padStart(2, "0")}`;
      if (!state.selectedDate.startsWith(prefix)) {
        state.selectedDate = `${prefix}-${state.calendarYear === 2026 ? "30" : "01"}`;
      }
      if (act.project_id !== undefined) {
        state.calendarProjectFilter = act.project_id;
      }
      if (typeof act.milestone_only === "boolean") {
        state.calendarMilestoneOnly = act.milestone_only;
      }
    }
  }
}

async function applyAgentActions(actions = []) {
  let needsProjectReload = false;
  let needsCalendarReload = false;
  for (const act of actions) {
    if (act.type === "FocusProject") needsProjectReload = true;
    if (act.type === "FocusDate" || act.type === "FocusMonth") needsCalendarReload = true;
  }
  stageAgentActionState(actions);
  if (needsProjectReload) {
    renderProjectsList();
    await loadSelectedProjectDetail();
  }
  if (needsCalendarReload) {
    await loadCalendarMonth();
  }
  syncContextIndicators();
}

async function sendAgentPrompt(promptText) {
  const prompt = (promptText || "").trim();
  if (!prompt || state.agentBusy) return;

  setAgentOpen(true);
  state.agentBusy = true;
  const heroSubmit = $("#hero-submit-btn");
  const agentSubmit = $("#agent-send-btn");
  if (heroSubmit) heroSubmit.disabled = true;
  if (agentSubmit) agentSubmit.disabled = true;
  appendAgentMessage("user", prompt);

  const log = $("#agent-messages");
  const thinkingRow = document.createElement("div");
  thinkingRow.className = "msg-row assistant";
  thinkingRow.innerHTML = `<div class="msg-bubble"><div class="typing-dots"><span></span><span></span><span></span></div></div>`;
  log.appendChild(thinkingRow);
  log.scrollTop = log.scrollHeight;

  try {
    const res = await api("/api/agent/assist", {
      method: "POST",
      body: JSON.stringify({
        prompt,
        selected_date: state.selectedDate,
        calendar_month: state.calendarMonth,
        selected_project_id: state.selectedProjectId,
      }),
    });

    thinkingRow.remove();
    appendAgentMessage("assistant", res.reply, res.cards || [], {
      mutated: Boolean(res.mutated),
    });
    renderAgentSuggestions(res.suggestions || []);

    if (res.mutated) {
      if (res.actions && res.actions.length > 0) {
        stageAgentActionState(res.actions);
      }
      await refreshAll();
    } else if (res.actions && res.actions.length > 0) {
      await applyAgentActions(res.actions);
    }
  } catch (err) {
    thinkingRow.remove();
    appendAgentMessage("assistant", `Something went wrong: ${err.message}`);
  } finally {
    state.agentBusy = false;
    if (heroSubmit) heroSubmit.disabled = false;
    if (agentSubmit) agentSubmit.disabled = false;
  }
}

async function loadAgentHistory() {
  try {
    const history = await api("/api/agent/history");
    if (!history || history.length === 0) {
      initAgentWelcome();
      return;
    }
    $("#agent-messages").innerHTML = "";
    for (const rec of history) {
      let cards = [];
      if (rec.cards_json) {
        try {
          cards = JSON.parse(rec.cards_json);
        } catch {
          cards = [];
        }
      }
      appendAgentMessage(rec.role, rec.content, cards, {
        createdAt: rec.created_at,
      });
    }
    renderAgentSuggestions([
      "Add weekly standup 4 times for BSH starting Jan 5",
      "Push all March plans back 1 week",
      "Search: Demo",
      "Briefing on all projects",
    ]);
  } catch {
    initAgentWelcome();
  }
}

function initAgentWelcome() {
  $("#agent-messages").innerHTML = "";
  appendAgentMessage(
    "assistant",
    "Hi! I'm **Blue Hat Agent**, built for **hack-mas 2026 → 2027**. Ask me in plain English to schedule tasks, create recurring sprints, shift dates in bulk, search plans, or find open weekdays.",
    [
      {
        kind: "summary",
        title: "Add milestone Final Review for BSH on March 15",
        subtitle: "Click to create immediately and jump to March 2027",
        badge: "Quick Run",
        color: "#38bdf8",
        prompt_action: "Add milestone Final Review for BSH on March 15",
      },
      {
        kind: "summary",
        title: "Recommend free weekdays in February",
        subtitle: "Finds open weekdays avoiding holidays and existing tasks",
        badge: "Smart Suggest",
        color: "#34d399",
        prompt_action: "Recommend free weekdays in February",
      },
    ]
  );
  renderAgentSuggestions([
    "Briefing on all projects",
    "Show February holidays",
    "Show upcoming milestones",
    "Help",
  ]);
}

/* ==================== VOICE INPUT ==================== */
function initVoiceInput() {
  const SpeechRecognition =
    window.SpeechRecognition || window.webkitSpeechRecognition;
  if (!SpeechRecognition) return;

  const buttons = [$("#hero-voice-btn"), $("#agent-voice-btn")].filter(Boolean);
  buttons.forEach((b) => b.classList.remove("hidden"));

  const recognition = new SpeechRecognition();
  recognition.lang = "en-US";
  recognition.interimResults = false;
  let activeBtn = null;
  let isListening = false;

  recognition.onstart = () => {
    isListening = true;
  };
  recognition.onresult = (event) => {
    const transcript = (event.results[0]?.[0]?.transcript || "").trim();
    if (transcript) {
      $("#agent-input").value = "";
      $("#hero-prompt-input").value = "";
      sendAgentPrompt(transcript);
    }
  };
  recognition.onend = () => {
    isListening = false;
    if (activeBtn) activeBtn.classList.remove("recording");
    activeBtn = null;
  };
  recognition.onerror = () => {
    isListening = false;
    if (activeBtn) activeBtn.classList.remove("recording");
    activeBtn = null;
    showToast("Voice input unavailable or canceled.");
  };

  buttons.forEach((btn) => {
    btn.addEventListener("click", () => {
      if (isListening) {
        try {
          recognition.stop();
        } catch {
          // ignore
        }
        return;
      }
      try {
        activeBtn = btn;
        btn.classList.add("recording");
        recognition.start();
        showToast("Listening for voice command...");
      } catch {
        isListening = false;
        activeBtn = null;
        btn.classList.remove("recording");
      }
    });
  });
}

/* ==================== AMBIENT WINTER SNOWFALL ==================== */
function initSnowfall() {
  const canvas = $("#snow-canvas");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  let w = 0;
  let h = 0;
  let flakes = [];
  let rafId = null;

  function resize() {
    w = canvas.width = window.innerWidth;
    h = canvas.height = window.innerHeight;
    const count = Math.min(64, Math.max(24, Math.floor(w / 24)));
    flakes = Array.from({ length: count }, () => ({
      x: Math.random() * w,
      y: Math.random() * h,
      r: Math.random() * 1.9 + 0.65,
      vy: Math.random() * 0.5 + 0.2,
      vx: Math.random() * 0.3 - 0.15,
      alpha: Math.random() * 0.48 + 0.15,
    }));
  }

  function tick() {
    if (!state.snowEnabled || document.hidden) {
      rafId = null;
      ctx.clearRect(0, 0, w, h);
      return;
    }
    ctx.clearRect(0, 0, w, h);
    for (const f of flakes) {
      f.y += f.vy;
      f.x += f.vx + Math.sin(f.y * 0.011) * 0.18;
      if (f.y > h + 6) {
        f.y = -6;
        f.x = Math.random() * w;
      }
      if (f.x > w + 6) f.x = -6;
      if (f.x < -6) f.x = w + 6;
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(224, 242, 254, ${f.alpha})`;
      ctx.fill();
    }
    rafId = requestAnimationFrame(tick);
  }

  syncSnowfallLoop = () => {
    if (state.snowEnabled && !document.hidden) {
      if (rafId === null) {
        rafId = requestAnimationFrame(tick);
      }
    } else {
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
        rafId = null;
      }
      ctx.clearRect(0, 0, w, h);
    }
  };

  resize();
  window.addEventListener("resize", resize);
  document.addEventListener("visibilitychange", syncSnowfallLoop);
  applyPreferences();
}

/* ==================== SANTA SLEIGH ==================== */
/** Flies the 12-frame sleigh across the sky, behind every panel, one pass after another. */
function initSleigh() {
  const canvas = $("#sleigh-canvas");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  const FRAME = { w: 900, h: 276, cols: 3, count: 12, fps: 14 };
  // Rudolph's nose in each frame, in frame pixels
  const NOSE = [
    [38, 112], [39, 110], [42, 105], [46, 97], [50, 91], [49, 89],
    [48, 87], [46, 86], [42, 86], [34, 93], [30, 102], [32, 108],
  ];
  const sheet = new Image();
  let ready = false;
  let vw = 0;
  let vh = 0;
  let dpr = 1;
  let rafId = null;
  let waitId = null;
  let last = 0;
  let pass = null;
  let passes = 0;
  let dust = [];

  function resize() {
    vw = window.innerWidth;
    vh = window.innerHeight;
    dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    canvas.width = Math.round(vw * dpr);
    canvas.height = Math.round(vh * dpr);
  }

  function startPass() {
    const band = $("#sky-band").getBoundingClientRect();
    const bandVisible = band.bottom > 90;
    // Most passes cross the open band. The others roam lower and farther away.
    const inBand = bandVisible && passes % 3 !== 2;
    const depth = inBand ? 1 : 0.55 + Math.random() * 0.35;
    const full = Math.min(680, Math.max(300, vw * 0.36));
    const width = Math.min(full, inBand ? band.height * 3.3 : full) * depth;
    const height = (width * FRAME.h) / FRAME.w;
    const y = inBand
      ? band.top + band.height * 0.46
      : vh * (0.2 + Math.random() * 0.45) + height / 2;
    pass = {
      dir: passes % 2 === 0 ? -1 : 1,
      width,
      height,
      y,
      swing: inBand ? Math.min(14, band.height * 0.07) : vh * 0.07,
      waves: 1.4 + Math.random() * 1.2,
      phase: Math.random() * Math.PI * 2,
      speed: Math.max(95, width * 0.27),
      travelled: 0,
      clock: 0,
    };
    passes += 1;
  }

  function drawDust(dt) {
    dust = dust.filter((p) => (p.life -= dt) > 0);
    ctx.globalCompositeOperation = "lighter";
    for (const p of dust) {
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.vy += 7 * dt;
      const a = Math.min(1, p.life / p.span) * (0.55 + 0.45 * Math.sin(p.life * 18 + p.seed));
      ctx.fillStyle = `rgba(255, ${p.tone}, 132, ${Math.max(0, a).toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalCompositeOperation = "source-over";
  }

  function drawSleigh(dt) {
    const p = pass;
    const span = vw + p.width * 1.2;
    p.travelled += p.speed * dt;
    p.clock += dt;
    const t = p.travelled / span;
    if (t >= 1) {
      pass = null;
      return;
    }
    const along = -p.width * 0.6 + p.travelled;
    const x = p.dir < 0 ? vw - along : along;
    const wave = p.phase + t * Math.PI * 2 * p.waves;
    const y = p.y + Math.sin(wave) * p.swing;
    const slope = (Math.cos(wave) * p.swing * Math.PI * 2 * p.waves) / span;
    const k = p.width / FRAME.w;
    const f = Math.floor(p.clock * FRAME.fps) % FRAME.count;

    ctx.save();
    ctx.translate(x, y);
    // The art faces left, so a pass to the right is mirrored.
    ctx.scale(p.dir < 0 ? 1 : -1, 1);
    ctx.rotate(-Math.atan(slope));
    ctx.drawImage(
      sheet,
      (f % FRAME.cols) * FRAME.w,
      Math.floor(f / FRAME.cols) * FRAME.h,
      FRAME.w,
      FRAME.h,
      -p.width / 2,
      -p.height / 2,
      p.width,
      p.height
    );
    const nx = NOSE[f][0] * k - p.width / 2;
    const ny = NOSE[f][1] * k - p.height / 2;
    const glowR = p.width * (0.05 + 0.008 * Math.sin(p.clock * 5));
    const glow = ctx.createRadialGradient(nx, ny, 0, nx, ny, glowR);
    glow.addColorStop(0, "rgba(255, 70, 50, 0.85)");
    glow.addColorStop(0.35, "rgba(255, 50, 40, 0.3)");
    glow.addColorStop(1, "rgba(255, 40, 40, 0)");
    ctx.globalCompositeOperation = "lighter";
    ctx.fillStyle = glow;
    ctx.beginPath();
    ctx.arc(nx, ny, glowR, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    if (dust.length < 90 && Math.random() < dt * 34) {
      const life = 1.4 + Math.random() * 1.8;
      dust.push({
        x: x - p.dir * p.width * (0.3 + Math.random() * 0.17),
        y: y + p.height * (0.36 + Math.random() * 0.1),
        vx: -p.dir * (6 + Math.random() * 16),
        vy: Math.random() * 8 - 3,
        r: (0.5 + Math.random() * 1.3) * (p.width / 560),
        tone: 190 + Math.floor(Math.random() * 50),
        seed: Math.random() * 6,
        life,
        span: life,
      });
    }
  }

  function tick(now) {
    // a frame can carry a timestamp from just before run()
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000 || 0));
    last = now;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, vw, vh);
    drawDust(dt);
    if (pass) drawSleigh(dt);
    if (pass || dust.length > 0) {
      rafId = requestAnimationFrame(tick);
      return;
    }
    rafId = null;
    waitId = setTimeout(run, 2500 + Math.random() * 3500);
  }

  function run() {
    waitId = null;
    if (!pass) startPass();
    last = performance.now();
    rafId = requestAnimationFrame(tick);
  }

  syncSleighLoop = () => {
    if (state.sleighEnabled && !sheet.src) {
      sheet.src = "scene/sleigh.webp";
      sheet.onload = () => {
        ready = true;
        syncSleighLoop();
      };
    }
    if (state.sleighEnabled && ready && !document.hidden) {
      if (rafId === null && waitId === null) run();
      return;
    }
    if (rafId !== null) cancelAnimationFrame(rafId);
    if (waitId !== null) clearTimeout(waitId);
    rafId = null;
    waitId = null;
    if (!state.sleighEnabled) {
      pass = null;
      dust = [];
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
    }
  };

  resize();
  window.addEventListener("resize", () => {
    resize();
    pass = null;
  });
  document.addEventListener("visibilitychange", syncSleighLoop);
}

/* ==================== BACKGROUND MUSIC ==================== */
/** Browsers only allow sound after a click or key press, so playback starts there. */
function initMusic() {
  const GESTURES = ["pointerup", "keydown"];
  let audio = null;
  let unlocked = false;
  let fadeId = null;

  const targetVolume = () => (state.musicVolume / 100) ** 1.6;

  function fadeIn() {
    clearInterval(fadeId);
    audio.volume = 0;
    fadeId = setInterval(() => {
      audio.volume = Math.min(targetVolume(), audio.volume + targetVolume() / 24);
      if (audio.volume >= targetVolume()) clearInterval(fadeId);
    }, 60);
  }

  syncMusic = () => {
    if (!state.musicEnabled || document.hidden) {
      clearInterval(fadeId);
      audio?.pause();
      return;
    }
    if (!unlocked) return;
    if (!audio) {
      audio = new Audio("audio/winter-night.mp3");
      audio.loop = true;
      audio.volume = 0;
    }
    if (!audio.paused) {
      clearInterval(fadeId);
      audio.volume = targetVolume();
      return;
    }
    audio.play().then(fadeIn, () => {
      // still blocked: wait for the next click or key press
      unlocked = false;
      listen();
    });
  };

  function unlock() {
    GESTURES.forEach((name) => document.removeEventListener(name, unlock, true));
    unlocked = true;
    syncMusic();
  }

  function listen() {
    GESTURES.forEach((name) => document.addEventListener(name, unlock, true));
  }

  listen();
  document.addEventListener("visibilitychange", () => syncMusic());
}

/* ==================== MODALS & NAVIGATION ==================== */
function populateProjectSelect(selectEl, selectedId = "") {
  const opts = [
    `<option value="">Unassigned (General Task / Goal)</option>`,
    ...state.projects.map(
      (p) =>
        `<option value="${p.id}" ${p.id === selectedId ? "selected" : ""}>[${escapeHtml(
          p.code
        )}] ${escapeHtml(p.name)}</option>`
    ),
  ];
  selectEl.innerHTML = opts.join("");
}

function populateCategorySelect(selectEl, selectedCategory = "Dev") {
  const cat = (selectedCategory || "Dev").trim() || "Dev";
  const categories = DEFAULT_PLAN_CATEGORIES.includes(cat)
    ? DEFAULT_PLAN_CATEGORIES
    : [...DEFAULT_PLAN_CATEGORIES, cat];
  selectEl.innerHTML = categories
    .map(
      (c) =>
        `<option value="${escapeHtml(c)}" ${c === cat ? "selected" : ""}>${escapeHtml(
          c
        )}</option>`
    )
    .join("");
}

function openModal(id, focusEl = null) {
  closeAllMenus();
  if (!getTopOpenModal() && document.activeElement instanceof HTMLElement) {
    lastFocusedBeforeModal = document.activeElement;
  }
  const modal = $(`#${id}`);
  if (!modal) return;
  modal.classList.remove("hidden");
  setTimeout(() => {
    const target = focusEl || getFocusableElements(modal)[0];
    target?.focus();
  }, 30);
}

function closeModal(id) {
  const modal = $(`#${id}`);
  if (!modal || modal.classList.contains("hidden")) return;
  modal.classList.add("hidden");
  if (id === "modal-confirm" && pendingConfirmResolver) {
    const resolve = pendingConfirmResolver;
    pendingConfirmResolver = null;
    resolve(false);
  }
  if (!getTopOpenModal() && lastFocusedBeforeModal instanceof HTMLElement) {
    const prev = lastFocusedBeforeModal;
    lastFocusedBeforeModal = null;
    if (prev.isConnected) prev.focus();
  }
}

function confirmAction({ title = "Confirm Action", message = "", confirmLabel = "Delete" } = {}) {
  if (pendingConfirmResolver) {
    pendingConfirmResolver(false);
    pendingConfirmResolver = null;
  }
  $("#modal-confirm-title").textContent = title;
  $("#modal-confirm-message").textContent = message;
  $("#confirm-ok-btn").textContent = confirmLabel;
  openModal("modal-confirm", $("#confirm-cancel-btn"));
  return new Promise((resolve) => {
    pendingConfirmResolver = resolve;
  });
}

function openProjectModal(project = null) {
  $("#modal-project-title").textContent = project
    ? "Edit Project"
    : "Create New Project";
  $("#proj-id").value = project?.id || "";
  $("#proj-name").value = project?.name || "";
  $("#proj-code").value = project?.code || "";
  $("#proj-status").value = project?.status || "Active";
  $("#proj-color").value = safeColor(project?.color);
  $("#proj-start").value = project ? project.start_date || "" : "2026-12-30";
  $("#proj-target").value = project ? project.target_date || "" : "2027-06-30";
  $("#proj-desc").value = project?.description || "";
  openModal("modal-project", $("#proj-name"));
}

function openPlanModal(plan = null, defaults = {}) {
  $("#modal-plan-title").textContent = plan
    ? "Edit Task / Milestone"
    : "Add Task / Milestone";
  $("#plan-id").value = plan?.id || "";
  $("#plan-title").value = plan?.title || "";
  $("#plan-date").value = plan?.date || defaults.date || state.selectedDate || "2026-12-31";
  populateProjectSelect(
    $("#plan-project"),
    plan?.project_id ?? defaults.projectId ?? ""
  );
  populateCategorySelect($("#plan-category"), plan?.category || "Dev");
  $("#plan-priority").value = plan?.priority || "Medium";
  $("#plan-status").value = plan?.status || "Planned";
  $("#plan-milestone").checked = Boolean(
    plan ? plan.is_milestone : defaults.isMilestone
  );
  $("#plan-note").value = plan?.note || "";
  const recRow = $("#plan-recurrence-row");
  if (plan) {
    recRow.classList.add("hidden");
  } else {
    recRow.classList.remove("hidden");
    $("#plan-repeat").value = "None";
    $("#plan-repeat-count").value = "4";
    $("#plan-repeat-count").disabled = true;
  }
  openModal("modal-plan", $("#plan-title"));
}

function openGoalModal(goal = null, defaults = {}) {
  $("#modal-goal-title").textContent = goal ? "Edit Goal" : "Add New Goal";
  $("#goal-id").value = goal?.id || "";
  $("#goal-title").value = goal?.title || "";
  $("#goal-quarter").value = String(goal?.quarter ?? 1);
  populateProjectSelect(
    $("#goal-project"),
    goal?.project_id ?? defaults.projectId ?? ""
  );
  const progress = goal?.progress ?? 0;
  $("#goal-progress").value = progress;
  $("#goal-progress-display").textContent = `${progress}%`;
  $("#goal-note").value = goal?.note || "";
  openModal("modal-goal", $("#goal-title"));
}

function switchView(viewName) {
  state.view = viewName;
  $$(".nav-tab").forEach((tab) => {
    const active = tab.dataset.view === viewName;
    tab.classList.toggle("active", active);
    tab.setAttribute("aria-selected", String(active));
  });
  $$(".mobile-nav-btn[data-view]").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.view === viewName);
  });
  $$(".view-section").forEach((sec) => {
    sec.classList.toggle("active", sec.id === `view-${viewName}`);
  });
}

async function downloadAuthorizedFile(url, filename) {
  let blob;
  if (state.staticDemo && window.BlueHatDemo) {
    blob = window.BlueHatDemo.exportBlob(url);
  } else {
    const res = await fetch(url, { credentials: "same-origin" });
    if (res.status === 401) {
      showAuthOverlay();
      throw new Error("Authentication required. Unlock the workspace and try again.");
    }
    if (!res.ok) {
      const data = await res.json().catch(() => ({}));
      throw new Error(data.error || "Failed to download file.");
    }
    blob = await res.blob();
  }
  const blobUrl = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = blobUrl;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(blobUrl);
}

function isTypingElement(el) {
  if (!el) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
}

/* ==================== EVENT BINDINGS ==================== */
function bindEvents() {
  setAgentOpen(state.agentOpen);
  applyPreferences();

  // Header dropdown popovers with keyboard navigation
  const bindDropdown = (anchorSel, btnSel, menuSel) => {
    const anchor = $(anchorSel);
    const btn = $(btnSel);
    const dd = $(menuSel);
    const getItems = () =>
      Array.from(dd.querySelectorAll('[role^="menuitem"]:not(.hidden)'));

    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const willOpen = dd.classList.contains("hidden");
      closeAllMenus();
      if (willOpen) {
        dd.classList.remove("hidden");
        btn.setAttribute("aria-expanded", "true");
        if (e.detail === 0) {
          getItems()[0]?.focus();
        }
      }
    });

    anchor.addEventListener("keydown", (e) => {
      if (dd.classList.contains("hidden")) {
        if (e.key === "ArrowDown" && e.target === btn) {
          e.preventDefault();
          closeAllMenus();
          dd.classList.remove("hidden");
          btn.setAttribute("aria-expanded", "true");
          getItems()[0]?.focus();
        }
        return;
      }
      if (e.target instanceof HTMLInputElement && e.key !== "Escape") return;
      const items = getItems();
      const idx = items.indexOf(document.activeElement);
      if (e.key === "ArrowDown") {
        e.preventDefault();
        items[(idx + 1) % items.length]?.focus();
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        items[(idx - 1 + items.length) % items.length]?.focus();
      } else if (e.key === "Home") {
        e.preventDefault();
        items[0]?.focus();
      } else if (e.key === "End") {
        e.preventDefault();
        items[items.length - 1]?.focus();
      } else if (e.key === "Escape") {
        e.preventDefault();
        closeAllMenus();
        btn.focus();
      }
    });
  };

  bindDropdown("#create-menu-anchor", "#btn-create-menu", "#create-dropdown");
  bindDropdown("#util-menu-anchor", "#btn-util-menu", "#util-dropdown");

  document.addEventListener("click", (e) => {
    if (
      !$("#create-menu-anchor").contains(e.target) &&
      !$("#util-menu-anchor").contains(e.target)
    ) {
      closeAllMenus();
    }
  });

  // Switches keep the menu open so that several settings can be changed in one go.
  $("#btn-toggle-sleigh").addEventListener("click", () => {
    state.sleighEnabled = !state.sleighEnabled;
    prefs.set("bsh_sleigh", state.sleighEnabled ? "1" : "0");
    applyPreferences();
  });
  $("#btn-toggle-snow").addEventListener("click", () => {
    state.snowEnabled = !state.snowEnabled;
    prefs.set("bsh_snow", state.snowEnabled ? "1" : "0");
    applyPreferences();
  });
  $("#btn-toggle-density").addEventListener("click", () => {
    state.compactDensity = !state.compactDensity;
    prefs.set("bsh_density", state.compactDensity ? "compact" : "standard");
    applyPreferences();
  });
  const toggleMusic = () => {
    state.musicEnabled = !state.musicEnabled;
    prefs.set("bsh_music", state.musicEnabled ? "1" : "0");
    applyPreferences();
  };
  $("#btn-toggle-music").addEventListener("click", toggleMusic);
  $("#btn-music-quick").addEventListener("click", toggleMusic);
  $("#music-volume").addEventListener("input", (e) => {
    state.musicVolume = Number(e.target.value);
    prefs.set("bsh_music_volume", String(state.musicVolume));
    applyPreferences();
  });

  $("#sky-when").addEventListener("click", (e) => jumpToDate(e.currentTarget.dataset.date));

  $("#btn-open-shortcuts").addEventListener("click", () => openModal("modal-shortcuts"));

  $("#btn-toggle-agent").addEventListener("click", () => {
    setAgentOpen(!state.agentOpen);
    if (state.agentOpen) $("#agent-input").focus();
  });
  $("#mobile-open-agent").addEventListener("click", () => {
    setAgentOpen(true);
    $("#agent-input").focus();
  });
  $("#agent-close-btn").addEventListener("click", () => setAgentOpen(false));
  $("#agent-backdrop").addEventListener("click", () => setAgentOpen(false));
  $("#agent-clear-btn").addEventListener("click", async () => {
    try {
      await api("/api/agent/history", { method: "DELETE" });
    } catch {
      // ignore
    }
    initAgentWelcome();
    showToast("Cleared Blue Hat chat history.");
  });

  // Export ICS / JSON Backup / JSON Import / Auth Lock
  $("#btn-export-ics").addEventListener("click", async () => {
    closeAllMenus();
    const params = new URLSearchParams();
    if (state.calendarProjectFilter) {
      params.set("project_id", state.calendarProjectFilter);
    }
    if (state.calendarMilestoneOnly) {
      params.set("milestone_only", "true");
    }
    const qs = params.toString() ? `?${params.toString()}` : "";
    try {
      await downloadAuthorizedFile(`/api/export/ics${qs}`, "blue-santa-hat-2026-2027.ics");
      showToast("Downloaded .ics calendar.");
    } catch (err) {
      showToast(err.message);
    }
  });

  $("#btn-export-json").addEventListener("click", async () => {
    closeAllMenus();
    try {
      await downloadAuthorizedFile("/api/export/json", "blue-santa-hat-backup.json");
      showToast("Downloaded workspace JSON backup.");
    } catch (err) {
      showToast(err.message);
    }
  });

  $("#btn-import-json").addEventListener("click", () => {
    closeAllMenus();
    $("#import-json-input").click();
  });

  $("#import-json-input").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const backup = JSON.parse(text);
      if (
        !backup ||
        !Array.isArray(backup.projects) ||
        !Array.isArray(backup.plans) ||
        !Array.isArray(backup.goals)
      ) {
        throw new Error("Invalid Blue Santa hat JSON backup format.");
      }
      const ok = await confirmAction({
        title: "Restore Backup",
        message: `Replace everything in this workspace with "${file.name}"?\n(${backup.projects.length} projects, ${backup.plans.length} tasks, ${backup.goals.length} goals)`,
        confirmLabel: "Replace All",
      });
      if (!ok) return;
      const res = await api("/api/import/json?mode=replace", {
        method: "POST",
        body: JSON.stringify(backup),
      });
      showToast(
        `Restored: ${res.imported_projects} projects · ${res.imported_plans} tasks · ${res.imported_goals} goals`,
        "success"
      );
      await refreshAll();
      await loadAgentHistory();
    } catch (err) {
      showToast(`JSON restore failed: ${err.message}`, "error");
    } finally {
      e.target.value = "";
    }
  });

  $("#plan-repeat").addEventListener("change", (e) => {
    $("#plan-repeat-count").disabled = e.target.value === "None";
  });

  $("#btn-lock-app").addEventListener("click", async () => {
    closeAllMenus();
    await fetch("/api/auth/logout", { method: "POST", credentials: "same-origin" });
    showAuthOverlay();
    showToast("Workspace locked.");
  });

  $("#form-auth-login").addEventListener("submit", async (e) => {
    e.preventDefault();
    const password = $("#auth-password-input").value;
    try {
      const res = await fetch("/api/auth/login", {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ password }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        showAuthOverlay(data.error || "Incorrect password.");
        return;
      }
      hideAuthOverlay();
      await bootstrapWorkspace();
      showToast("Workspace unlocked.");
    } catch (err) {
      showAuthOverlay(err.message);
    }
  });

  // Hero Command Form (auto-resizing textarea)
  setupCommandTextarea($("#hero-prompt-input"), $("#hero-agent-form"));
  $("#hero-agent-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $("#hero-prompt-input");
    const prompt = input.value.trim();
    if (!prompt) return;
    input.value = "";
    autoResizeTextarea(input);
    await sendAgentPrompt(prompt);
  });

  $("#hero-quick-prompts").querySelectorAll("[data-prompt]").forEach((btn) => {
    btn.addEventListener("click", () => sendAgentPrompt(btn.dataset.prompt));
  });

  // Agent Chat Form (auto-resizing textarea)
  setupCommandTextarea($("#agent-input"), $("#agent-chat-form"));
  $("#agent-chat-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $("#agent-input");
    const prompt = input.value.trim();
    if (!prompt) return;
    input.value = "";
    autoResizeTextarea(input);
    await sendAgentPrompt(prompt);
  });

  // Kanban Live Filter & Inline Fast Task Entry
  $("#kanban-filter-input").addEventListener("input", (e) => {
    state.kanbanFilter = e.target.value;
    renderProjectWorkspace();
  });

  $("#kanban-quick-add-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $("#kanban-quick-input");
    const title = input.value.trim();
    if (!title || !state.selectedProjectId || input.disabled) return;
    const proj = getProjectById(state.selectedProjectId);
    const defaultDate =
      state.selectedDate &&
      (state.selectedDate.startsWith("2026-12-") || state.selectedDate.startsWith("2027-"))
        ? state.selectedDate
        : proj?.start_date || "2026-12-31";

    input.disabled = true;
    try {
      await api("/api/plans", {
        method: "POST",
        body: JSON.stringify({
          title,
          date: defaultDate,
          project_id: state.selectedProjectId,
          category: "Dev",
          priority: "Medium",
          status: "Planned",
          is_milestone: false,
        }),
      });
      input.value = "";
      showToast(`Quick-added "${title}".`, "success");
      await refreshAll();
    } catch (err) {
      showToast(err.message, "error");
    } finally {
      input.disabled = false;
      input.focus();
    }
  });

  // Global Keyboard Shortcuts & Modal Focus Trap
  document.addEventListener("keydown", async (e) => {
    const topModal = getTopOpenModal();
    if (topModal && e.key === "Tab") {
      const focusables = getFocusableElements(topModal);
      if (focusables.length > 0) {
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (e.shiftKey && (document.activeElement === first || !topModal.contains(document.activeElement))) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && (document.activeElement === last || !topModal.contains(document.activeElement))) {
          e.preventDefault();
          first.focus();
        }
      }
      return;
    }

    if (isWorkspaceLocked()) {
      return;
    }
    if (topModal && e.key !== "Escape") {
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      $("#hero-prompt-input").focus();
      $("#hero-prompt-input").select();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "/") {
      e.preventDefault();
      setAgentOpen(!state.agentOpen);
      if (state.agentOpen) $("#agent-input").focus();
      return;
    }
    if (e.key === "Escape") {
      closeAllMenus();
      if (topModal && topModal.id && topModal.id !== "auth-overlay") {
        closeModal(topModal.id);
        return;
      }
      if (window.innerWidth < 1240 && state.agentOpen) setAgentOpen(false);
      return;
    }

    if (isTypingElement(document.activeElement) || e.ctrlKey || e.metaKey || e.altKey) {
      return;
    }

    if (e.key === "1") {
      switchView("projects");
    } else if (e.key === "2") {
      switchView("calendar");
    } else if (e.key === "3") {
      switchView("roadmap");
    } else if (e.key.toLowerCase() === "n") {
      e.preventDefault();
      openPlanModal(null, { projectId: state.selectedProjectId || "" });
    } else if (e.key === "?") {
      e.preventDefault();
      openModal("modal-shortcuts");
    } else if (state.view === "calendar" && e.key === "ArrowLeft") {
      await stepCalendarMonth(-1);
    } else if (state.view === "calendar" && e.key === "ArrowRight") {
      await stepCalendarMonth(1);
    }
  });

  $$(".nav-tab, .mobile-nav-btn[data-view]").forEach((tab) => {
    tab.addEventListener("click", () => switchView(tab.dataset.view));
  });

  $("#project-status-filter").querySelectorAll(".pill").forEach((pill) => {
    pill.addEventListener("click", () => {
      state.projectStatusFilter = pill.dataset.status;
      $("#project-status-filter")
        .querySelectorAll(".pill")
        .forEach((el) => el.classList.toggle("active", el === pill));
      renderProjectsList();
    });
  });

  $("#ms-tracker-filter").querySelectorAll(".pill").forEach((pill) => {
    pill.addEventListener("click", () => {
      state.milestoneTrackerFilter = pill.dataset.msFilter;
      $("#ms-tracker-filter")
        .querySelectorAll(".pill")
        .forEach((el) => el.classList.toggle("active", el === pill));
      renderMilestoneTracker();
    });
  });

  $("#btn-new-project").addEventListener("click", () => openProjectModal());
  $("#roadmap-new-project").addEventListener("click", () => openProjectModal());
  $("#btn-new-plan").addEventListener("click", () =>
    openPlanModal(null, { projectId: state.selectedProjectId || "" })
  );
  $("#btn-new-goal").addEventListener("click", () =>
    openGoalModal(null, { projectId: state.selectedProjectId || "" })
  );
  $("#goals-new-btn").addEventListener("click", () => openGoalModal());

  // Workspace actions
  $("#ws-ask-agent").addEventListener("click", () => {
    const proj = getProjectById(state.selectedProjectId);
    if (proj) sendAgentPrompt(`Briefing on ${proj.code}`);
  });
  $("#ws-add-task").addEventListener("click", () =>
    openPlanModal(null, { projectId: state.selectedProjectId || "" })
  );
  $("#ws-add-milestone").addEventListener("click", () =>
    openPlanModal(null, {
      projectId: state.selectedProjectId || "",
      isMilestone: true,
    })
  );
  $("#ws-add-goal").addEventListener("click", () =>
    openGoalModal(null, { projectId: state.selectedProjectId || "" })
  );
  $("#ws-open-calendar").addEventListener("click", async () => {
    if (!state.selectedProjectId) return;
    state.calendarProjectFilter = state.selectedProjectId;
    const proj = getProjectById(state.selectedProjectId);
    if (proj?.start_date) {
      state.calendarYear = Number(proj.start_date.slice(0, 4));
      state.calendarMonth = Number(proj.start_date.slice(5, 7));
      state.selectedDate = proj.start_date;
    }
    switchView("calendar");
    await loadCalendarMonth();
  });
  $("#ws-edit-project").addEventListener("click", () => {
    const proj = getProjectById(state.selectedProjectId);
    if (proj) openProjectModal(proj);
  });
  $("#ws-delete-project").addEventListener("click", async () => {
    const proj = getProjectById(state.selectedProjectId);
    if (!proj) return;
    const ok = await confirmAction({
      title: "Delete Project",
      message: `Delete project "${proj.name}"?\n(Linked tasks will remain as general plans.)`,
      confirmLabel: "Delete Project",
    });
    if (!ok) return;
    await withSubmitting($("#ws-delete-project"), async () => {
      try {
        await api(`/api/projects/${proj.id}`, { method: "DELETE" });
        state.selectedProjectId = null;
        showToast("Project deleted.", "success");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });

  // Calendar controls
  $("#cal-prev-month").addEventListener("click", async () => {
    await stepCalendarMonth(-1);
  });
  $("#cal-next-month").addEventListener("click", async () => {
    await stepCalendarMonth(1);
  });
  $("#cal-milestone-only").addEventListener("change", async (e) => {
    state.calendarMilestoneOnly = e.target.checked;
    await loadCalendarMonth();
  });
  const openAddPlanForSelectedDate = () =>
    openPlanModal(null, {
      date: state.selectedDate,
      projectId: state.calendarProjectFilter || "",
    });
  $("#day-add-plan").addEventListener("click", openAddPlanForSelectedDate);
  $("#cal-mobile-add-btn")?.addEventListener("click", openAddPlanForSelectedDate);
  $("#cal-mobile-jump-btn")?.addEventListener("click", () => {
    $("#day-panel")?.scrollIntoView({ behavior: "smooth", block: "start" });
  });
  $("#day-ask-free").addEventListener("click", () => {
    const mInfo = CALENDAR_MONTHS.find(
      (x) => x.year === state.calendarYear && x.month === state.calendarMonth
    );
    const label = mInfo ? mInfo.label : `${state.calendarYear}-${state.calendarMonth}`;
    sendAgentPrompt(`Recommend free weekdays in ${label}`);
  });
  $("#day-ask-holidays").addEventListener("click", () => {
    const mInfo = CALENDAR_MONTHS.find(
      (x) => x.year === state.calendarYear && x.month === state.calendarMonth
    );
    const label = mInfo ? mInfo.label : `${state.calendarYear}-${state.calendarMonth}`;
    sendAgentPrompt(`Show holidays in ${label}`);
  });

  // Close & Confirm modals
  $$("[data-close]").forEach((btn) => {
    btn.addEventListener("click", () => closeModal(btn.dataset.close));
  });
  $("#confirm-ok-btn")?.addEventListener("click", () => {
    const resolve = pendingConfirmResolver;
    pendingConfirmResolver = null;
    closeModal("modal-confirm");
    if (resolve) resolve(true);
  });
  $("#confirm-cancel-btn")?.addEventListener("click", () => closeModal("modal-confirm"));
  $("#confirm-close-btn")?.addEventListener("click", () => closeModal("modal-confirm"));
  $$(".modal-backdrop").forEach((backdrop) => {
    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop && backdrop.id) {
        closeModal(backdrop.id);
      }
    });
  });

  $("#proj-color-swatches").querySelectorAll("button").forEach((sw) => {
    sw.addEventListener("click", () => {
      $("#proj-color").value = sw.dataset.color;
    });
  });

  $("#goal-progress").addEventListener("input", (e) => {
    $("#goal-progress-display").textContent = `${e.target.value}%`;
  });

  // Submit: Project
  $("#form-project").addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget;
    const id = $("#proj-id").value;
    const payload = {
      name: $("#proj-name").value.trim(),
      code: $("#proj-code").value.trim(),
      color: $("#proj-color").value,
      status: $("#proj-status").value,
      start_date: $("#proj-start").value || null,
      target_date: $("#proj-target").value || null,
      description: $("#proj-desc").value.trim(),
    };
    await withSubmitting(form, async () => {
      try {
        if (id) {
          await api(`/api/projects/${id}`, {
            method: "PUT",
            body: JSON.stringify(payload),
          });
          showToast("Project updated.", "success");
        } else {
          const created = await api("/api/projects", {
            method: "POST",
            body: JSON.stringify(payload),
          });
          state.selectedProjectId = created.id;
          showToast("New project created.", "success");
        }
        closeModal("modal-project");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });

  // Submit: Plan
  $("#form-plan").addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget;
    const id = $("#plan-id").value;
    const projVal = $("#plan-project").value;
    const payload = {
      title: $("#plan-title").value.trim(),
      date: $("#plan-date").value,
      project_id: projVal ? projVal : null,
      category: $("#plan-category").value,
      priority: $("#plan-priority").value,
      status: $("#plan-status").value,
      is_milestone: $("#plan-milestone").checked,
      note: $("#plan-note").value.trim(),
    };
    if (!id) {
      payload.repeat = $("#plan-repeat").value || "None";
      payload.repeat_count = Number($("#plan-repeat-count").value) || 4;
    }
    await withSubmitting(form, async () => {
      try {
        if (id) {
          await api(`/api/plans/${id}`, {
            method: "PUT",
            body: JSON.stringify(payload),
          });
          showToast("Task updated.", "success");
        } else {
          const { headers } = await apiWithMeta("/api/plans", {
            method: "POST",
            body: JSON.stringify(payload),
          });
          const createdCount = Number(headers.get("x-created-count") || "1");
          showToast(
            createdCount > 1
              ? `Scheduled ${createdCount} recurring tasks.`
              : "New task added.",
            "success"
          );
        }
        closeModal("modal-plan");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });

  // Submit: Goal
  $("#form-goal").addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget;
    const id = $("#goal-id").value;
    const projVal = $("#goal-project").value;
    const payload = {
      title: $("#goal-title").value.trim(),
      quarter: Number($("#goal-quarter").value),
      project_id: projVal ? projVal : null,
      progress: Number($("#goal-progress").value),
      note: $("#goal-note").value.trim(),
    };
    await withSubmitting(form, async () => {
      try {
        if (id) {
          await api(`/api/goals/${id}`, {
            method: "PUT",
            body: JSON.stringify(payload),
          });
          showToast("Goal updated.", "success");
        } else {
          await api("/api/goals", {
            method: "POST",
            body: JSON.stringify(payload),
          });
          showToast("New goal added.", "success");
        }
        closeModal("modal-goal");
        await refreshAll();
      } catch (err) {
        showToast(err.message, "error");
      }
    });
  });
}

async function bootstrapWorkspace() {
  const cfg = await api("/api/config");
  state.authEnabled = Boolean(cfg.auth_enabled);
  $("#btn-lock-app").classList.toggle("hidden", !state.authEnabled);
  $("#demo-mode-banner")?.classList.toggle("hidden", !state.staticDemo);
  const badge = $("#agent-engine-badge");
  if (badge) {
    badge.textContent =
      cfg.llm_mode === "demo-browser"
        ? "DEMO · BROWSER"
        : cfg.llm_mode === "hybrid-gemini"
        ? "HYBRID GEMINI"
        : cfg.llm_mode === "hybrid-openai"
        ? "HYBRID OPENAI"
        : "LOCAL ENGINE";
  }
  await refreshAll();
  await loadAgentHistory();

  const initialView = new URLSearchParams(window.location.search).get("view");
  if (initialView && ["projects", "calendar", "roadmap"].includes(initialView)) {
    switchView(initialView);
  }
}

function initRainbowClickEffect() {
  const TARGET_SEL =
    ".nav-tab, .mobile-nav-btn, .dropdown-item, .btn, .mini-btn, .icon-btn, .quick-chip, .pill, .proj-filter-chip, .toggle-chip, .month-btn, .project-card, .cal-cell:not(.empty), .agent-card";

  const triggerSpin = (node) => {
    if (!node || !(node instanceof HTMLElement)) return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    if (window.getComputedStyle(node).position === "static") {
      node.classList.add("rb-pos-rel");
    }
    node.classList.remove("rainbow-click-fx");
    void node.offsetWidth;
    node.classList.add("rainbow-click-fx");
    if (node._rbTimer) clearTimeout(node._rbTimer);
    node._rbTimer = setTimeout(() => {
      node.classList.remove("rainbow-click-fx");
    }, 1220);
  };

  const buildReconnectSelector = (el) => {
    const esc = (v) => (window.CSS?.escape ? window.CSS.escape(v) : String(v).replace(/"/g, '\\"'));
    if (el.classList.contains("project-card") && el.dataset.projectId) {
      return `.project-card[data-project-id="${esc(el.dataset.projectId)}"]`;
    }
    if (el.classList.contains("cal-cell") && el.dataset.date) {
      return `.cal-cell[data-date="${esc(el.dataset.date)}"]`;
    }
    if (el.classList.contains("month-btn") && el.dataset.year && el.dataset.month) {
      return `.month-btn[data-year="${esc(el.dataset.year)}"][data-month="${esc(el.dataset.month)}"]`;
    }
    if (el.classList.contains("proj-filter-chip") && el.dataset.pid !== undefined) {
      return `.proj-filter-chip[data-pid="${esc(el.dataset.pid)}"]`;
    }
    return null;
  };

  document.addEventListener(
    "click",
    (e) => {
      const target = e.target instanceof Element ? e.target.closest(TARGET_SEL) : null;
      if (!target) return;
      const selector = buildReconnectSelector(target);
      triggerSpin(target);
      if (selector) {
        const rebindIfReplaced = () => {
          if (!target.isConnected) {
            const replacement = document.querySelector(selector);
            if (replacement) triggerSpin(replacement);
          }
        };
        requestAnimationFrame(rebindIfReplaced);
        setTimeout(rebindIfReplaced, 90);
      }
    },
    true
  );
}

/** Returns null when no Blue Santa hat server answers, as on GitHub Pages. */
async function fetchAuthStatus() {
  try {
    const res = await fetch("/api/auth/status", { credentials: "same-origin" });
    const type = (res.headers.get("content-type") || "").toLowerCase();
    return res.ok && type.includes("application/json") ? await res.json() : null;
  } catch {
    return null;
  }
}

document.addEventListener("DOMContentLoaded", async () => {
  initSleigh();
  initMusic();
  initSnowfall();
  initVoiceInput();
  initKanbanDropZones();
  initRainbowClickEffect();
  bindEvents();

  $("#btn-reset-demo")?.addEventListener("click", async () => {
    const ok = await confirmAction({
      title: "Reset Demo Data",
      message: "Reset all browser demo projects, tasks, goals, and chat history back to the hack-mas 2026 starter seed?",
      confirmLabel: "Reset Demo",
    });
    if (!ok || !window.BlueHatDemo) return;
    window.BlueHatDemo.reset();
    state.selectedProjectId = null;
    await refreshAll();
    await loadAgentHistory();
    showToast("Demo data reset to starter seed.", "success");
  });

  const forceDemo = new URLSearchParams(window.location.search).get("demo") === "1";
  const auth = forceDemo ? null : await fetchAuthStatus();
  if (!auth) {
    if (!window.BlueHatDemo) {
      showToast("The Blue Santa hat server cannot be reached.", "error");
      return;
    }
    state.staticDemo = true;
  } else {
    state.authEnabled = Boolean(auth.auth_enabled);
    if (auth.auth_enabled && !auth.authenticated) {
      showAuthOverlay();
      return;
    }
  }
  try {
    await bootstrapWorkspace();
  } catch (err) {
    showToast(`Failed to load the workspace: ${err.message}`, "error");
  }
});
