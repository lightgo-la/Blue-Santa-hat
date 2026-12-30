(() => {
  const STORAGE_KEY = "blue_santa_hat_static_demo_v1";

  const HOLIDAYS_2027 = [
    [1, 1, "New Year's Day", false],
    [2, 6, "Lunar New Year Holiday", false],
    [2, 7, "Lunar New Year", false],
    [2, 8, "Lunar New Year Holiday", false],
    [2, 9, "Lunar New Year (Substitute)", true],
    [3, 1, "Independence Movement Day", false],
    [5, 5, "Children's Day", false],
    [5, 13, "Buddha's Birthday", false],
    [6, 6, "Memorial Day", false],
    [8, 15, "Liberation Day", false],
    [8, 16, "Liberation Day (Substitute)", true],
    [9, 14, "Chuseok Holiday", false],
    [9, 15, "Chuseok", false],
    [9, 16, "Chuseok Holiday", false],
    [10, 3, "National Foundation Day", false],
    [10, 4, "National Foundation Day (Substitute)", true],
    [10, 9, "Hangul Day", false],
    [10, 11, "Hangul Day (Substitute)", true],
    [12, 25, "Christmas Day", false],
    [12, 27, "Christmas Day (Substitute)", true],
  ];

  const MONTH_NAMES = {
    january: 1, jan: 1,
    february: 2, feb: 2,
    march: 3, mar: 3,
    april: 4, apr: 4,
    may: 5,
    june: 6, jun: 6,
    july: 7, jul: 7,
    august: 8, aug: 8,
    september: 9, sept: 9, sep: 9,
    october: 10, oct: 10,
    november: 11, nov: 11,
    december: 12, dec: 12,
  };

  function uid() {
    if (window.crypto?.randomUUID) return window.crypto.randomUUID();
    return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
      const r = (Math.random() * 16) | 0;
      return (c === "x" ? r : (r & 0x3) | 0x8).toString(16);
    });
  }

  function nowIso() {
    return new Date().toISOString();
  }

  function pad2(n) {
    return String(n).padStart(2, "0");
  }

  function daysInMonth(year, month) {
    return new Date(year, month, 0).getDate();
  }

  function isValidPlannerDateStr(dateStr) {
    return typeof dateStr === "string" && /^\d{4}-\d{2}-\d{2}$/.test(dateStr) &&
      dateStr >= "2026-12-01" && dateStr <= "2027-12-31";
  }

  function addDaysStr(dateStr, deltaDays) {
    const [y, m, d] = dateStr.split("-").map(Number);
    const dt = new Date(Date.UTC(y, m - 1, d + deltaDays));
    const res = `${dt.getUTCFullYear()}-${pad2(dt.getUTCMonth() + 1)}-${pad2(dt.getUTCDate())}`;
    if (res < "2026-12-01") return "2026-12-01";
    if (res > "2027-12-31") return "2027-12-31";
    return res;
  }

  function holidaysForYearMonth(year, month) {
    if (year === 2026 && month === 12) {
      return [{ date: "2026-12-25", name: "Christmas Day", is_substitute: false }];
    }
    if (year === 2027) {
      return HOLIDAYS_2027.filter(([m]) => m === month).map(([m, d, name, isSub]) => ({
        date: `2027-${pad2(m)}-${pad2(d)}`,
        name,
        is_substitute: isSub,
      }));
    }
    return [];
  }

  function createSeedStore() {
    const pHack = "11111111-1111-4111-8111-111111111101";
    const pBsh = "11111111-1111-4111-8111-111111111102";
    const pRust = "11111111-1111-4111-8111-111111111103";
    const pSnow = "11111111-1111-4111-8111-111111111104";
    const ts = nowIso();

    return {
      projects: [
        {
          id: pHack,
          name: "hack-mas 2026 Sprint",
          code: "HACK",
          color: "#fbbf24",
          status: "Active",
          start_date: "2026-12-30",
          target_date: "2026-12-31",
          description: "Two-day holiday hackathon by jsmyn.labs on Devfolio — Code. Create. Celebrate.",
          created_at: ts,
        },
        {
          id: pBsh,
          name: "Blue Santa hat 2027",
          code: "BSH",
          color: "#38bdf8",
          status: "Active",
          start_date: "2026-12-30",
          target_date: "2027-03-31",
          description: "Rust Axum + SQLite project, Kanban, and calendar studio with Blue Hat agent",
          created_at: ts,
        },
        {
          id: pRust,
          name: "Rust Systems Architecture Series",
          code: "RUST",
          color: "#818cf8",
          status: "Active",
          start_date: "2027-01-15",
          target_date: "2027-06-30",
          description: "Publish 12 practical Rust backend & SQLite engineering articles with benchmarks",
          created_at: ts,
        },
        {
          id: pSnow,
          name: "Winter Productivity SaaS Beta",
          code: "SNOW",
          color: "#34d399",
          status: "Planning",
          start_date: "2027-04-01",
          target_date: "2027-10-31",
          description: "Team schedule sync, milestone alerts, and mobile PWA closed beta",
          created_at: ts,
        },
      ],
      goals: [
        {
          id: uid(),
          quarter: 1,
          title: "Ship Blue Santa hat for hack-mas & self-host v1.0",
          progress: 75,
          project_id: pBsh,
          note: "Complete hack-mas Devfolio submission and polish 2027 workspace",
          created_at: ts,
        },
        {
          id: uid(),
          quarter: 2,
          title: "Complete 12-part Rust & Web Backend Series",
          progress: 35,
          project_id: pRust,
          note: "Publish biweekly deep dives with reproducible benchmarks",
          created_at: ts,
        },
        {
          id: uid(),
          quarter: 3,
          title: "Onboard 50 beta users to Winter Productivity SaaS",
          progress: 15,
          project_id: pSnow,
          note: "Validate core calendar + Kanban workflows and collect feedback",
          created_at: ts,
        },
        {
          id: uid(),
          quarter: 4,
          title: "2027 Retrospective & 2028 Roadmap Lock",
          progress: 0,
          project_id: pHack,
          note: "Carry forward hackathon momentum into next year's milestones",
          created_at: ts,
        },
        {
          id: uid(),
          quarter: 0,
          title: "Workout 3x/week & sustain healthy builder rhythm",
          progress: 30,
          project_id: null,
          note: "Keep consistent energy throughout the year without burnout",
          created_at: ts,
        },
      ],
      plans: [
        {
          id: uid(),
          date: "2026-12-30",
          title: "hack-mas Day 1: Kickoff, Axum + SQLite Schema & UI Prototype",
          category: "Dev",
          status: "Done",
          priority: "High",
          is_milestone: true,
          project_id: pHack,
          note: "jsmyn.labs hack-mas Dec 30 opening sprint",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2026-12-31",
          title: "hack-mas Day 2: Devfolio Submission & Live Demo Milestone",
          category: "Dev",
          status: "InProgress",
          priority: "High",
          is_milestone: true,
          project_id: pHack,
          note: "Final polish, English UI, tests, and Devfolio submission",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2026-12-31",
          title: "New Year's Eve Builder Celebration & 2027 Goal Sync",
          category: "Personal",
          status: "Planned",
          priority: "Medium",
          is_milestone: false,
          project_id: pHack,
          note: "Code. Create. Celebrate. Transition Dec 2026 sprint into 2027",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-01-04",
          title: "Finalize Axum + SQLite Project Domain Schema",
          category: "Dev",
          status: "Done",
          priority: "High",
          is_milestone: true,
          project_id: pBsh,
          note: "Project-Task-Goal relational schema finalized",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-01-12",
          title: "Implement Kanban Board & Auto Progress Rollup",
          category: "Dev",
          status: "Done",
          priority: "High",
          is_milestone: false,
          project_id: pBsh,
          note: "Automatically compute completion rate from finished tasks",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-01-20",
          title: "2027 Calendar Project Filtering & Milestone Highlights",
          category: "Dev",
          status: "InProgress",
          priority: "High",
          is_milestone: false,
          project_id: pBsh,
          note: "Color badges and project deadline indicators",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-01-28",
          title: "Blue Santa hat MVP Internal Demo",
          category: "Dev",
          status: "Planned",
          priority: "High",
          is_milestone: true,
          project_id: pBsh,
          note: "End-to-end project workflow review milestone",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-01-18",
          title: "Article 1 Draft: Axum Routers & Shared State Patterns",
          category: "Study",
          status: "InProgress",
          priority: "Medium",
          is_milestone: false,
          project_id: pRust,
          note: "Compile benchmark tables and clean examples",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-02-02",
          title: "Article 2: Practical SQLite + sqlx Migrations",
          category: "Study",
          status: "Planned",
          priority: "Medium",
          is_milestone: false,
          project_id: pRust,
          note: "Cover WAL mode and indexing strategies",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-02-07",
          title: "Lunar New Year Family Gathering & Rest",
          category: "Personal",
          status: "Planned",
          priority: "Low",
          is_milestone: false,
          project_id: null,
          note: "Holiday recharge",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-03-26",
          title: "Blue Santa hat v1.0 Public Release",
          category: "Dev",
          status: "Planned",
          priority: "High",
          is_milestone: true,
          project_id: pBsh,
          note: "Multi-stage Docker image packaging and deployment",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-04-05",
          title: "SaaS Requirements Spec & Wireframe Kickoff",
          category: "Design",
          status: "Planned",
          priority: "High",
          is_milestone: true,
          project_id: pSnow,
          note: "Define core user journeys and permission model",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-06-25",
          title: "Complete 12-Part Rust Series & Publish E-Book",
          category: "Study",
          status: "Planned",
          priority: "High",
          is_milestone: true,
          project_id: pRust,
          note: "Publish first-half writing retrospective",
          created_at: ts,
        },
        {
          id: uid(),
          date: "2027-09-20",
          title: "Winter Productivity SaaS Closed Beta Launch",
          category: "Work",
          status: "Planned",
          priority: "High",
          is_milestone: true,
          project_id: pSnow,
          note: "Invite early testers and open feedback channel",
          created_at: ts,
        },
      ],
      agent_messages: [],
    };
  }

  function loadStore() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed && Array.isArray(parsed.projects) && Array.isArray(parsed.plans) && Array.isArray(parsed.goals)) {
          parsed.agent_messages = Array.isArray(parsed.agent_messages) ? parsed.agent_messages : [];
          return parsed;
        }
      }
    } catch {
      // fall through to seed
    }
    const seeded = createSeedStore();
    saveStore(seeded);
    return seeded;
  }

  function saveStore(store) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(store));
    } catch {
      // ignore storage quota errors
    }
  }

  function sortPlans(plans) {
    return [...plans].sort((a, b) => a.date.localeCompare(b.date) || a.title.localeCompare(b.title));
  }

  function buildProjectOverview(store, p) {
    const linked = sortPlans(store.plans.filter((pl) => pl.project_id === p.id));
    const total = linked.length;
    const done = linked.filter((pl) => pl.status === "Done").length;
    const milestones = linked.filter((pl) => pl.is_milestone);
    const doneMilestones = milestones.filter((pl) => pl.status === "Done").length;
    const nextMs = milestones.find((pl) => pl.status !== "Done") || null;
    const rate = total > 0 ? Math.round((done / total) * 100) : p.status === "Completed" ? 100 : 0;
    return {
      ...p,
      total_plans: total,
      done_count: done,
      milestone_count: milestones.length,
      done_milestone_count: doneMilestones,
      completion_rate: rate,
      next_milestone: nextMs
        ? { id: nextMs.id, date: nextMs.date, title: nextMs.title, status: nextMs.status }
        : null,
    };
  }

  function computeSummary(store) {
    const total_projects = store.projects.length;
    const active_projects = store.projects.filter((p) => p.status === "Active").length;
    const completed_projects = store.projects.filter((p) => p.status === "Completed").length;
    const total_plans = store.plans.length;
    const planned_count = store.plans.filter((p) => p.status === "Planned").length;
    const in_progress_count = store.plans.filter((p) => p.status === "InProgress").length;
    const done_count = store.plans.filter((p) => p.status === "Done").length;
    const total_milestones = store.plans.filter((p) => p.is_milestone).length;
    const done_milestones = store.plans.filter((p) => p.is_milestone && p.status === "Done").length;
    const total_goals = store.goals.length;
    const avg_goal_progress =
      total_goals > 0
        ? Math.round(store.goals.reduce((acc, g) => acc + Number(g.progress || 0), 0) / total_goals)
        : 0;

    const countMonth = (prefix, month) => {
      const subset = store.plans.filter((p) => p.date.startsWith(prefix));
      return {
        month,
        total: subset.length,
        done: subset.filter((p) => p.status === "Done").length,
        milestones: subset.filter((p) => p.is_milestone).length,
      };
    };

    const dec_2026 = countMonth("2026-12-", 12);
    const monthly_counts = Array.from({ length: 12 }, (_, i) => countMonth(`2027-${pad2(i + 1)}-`, i + 1));

    return {
      year: 2027,
      total_projects,
      active_projects,
      completed_projects,
      total_plans,
      planned_count,
      in_progress_count,
      done_count,
      total_milestones,
      done_milestones,
      avg_goal_progress,
      total_goals,
      dec_2026,
      monthly_counts,
    };
  }

  function expandDates(startStr, repeat, count) {
    if (!repeat || repeat === "None") return [startStr];
    const limit = Math.max(1, Math.min(24, Number(count) || 4));
    const dates = [];
    const [sy, sm, sd] = startStr.split("-").map(Number);
    for (let i = 0; i < limit; i++) {
      let dStr;
      if (repeat === "Weekly") {
        dStr = addDaysStr(startStr, 7 * i);
      } else if (repeat === "Biweekly") {
        dStr = addDaysStr(startStr, 14 * i);
      } else {
        const totalM = sy * 12 + (sm - 1) + i;
        const y = Math.floor(totalM / 12);
        const m = (totalM % 12) + 1;
        const d = Math.min(sd, daysInMonth(y, m));
        dStr = `${y}-${pad2(m)}-${pad2(d)}`;
      }
      if (isValidPlannerDateStr(dStr) && !dates.includes(dStr)) {
        dates.push(dStr);
      }
    }
    return dates.length > 0 ? dates : [startStr];
  }

  function parsePromptDate(prompt, anchor) {
    const iso = prompt.match(/\b(202[67])-(\d{1,2})-(\d{1,2})\b/);
    if (iso) {
      const candidate = `${iso[1]}-${pad2(Number(iso[2]))}-${pad2(Number(iso[3]))}`;
      if (isValidPlannerDateStr(candidate)) return candidate;
    }
    const md = prompt.match(/\b(january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\s+(\d{1,2})(?:,?\s*(202[67]))?\b/i);
    if (md) {
      const mon = MONTH_NAMES[md[1].toLowerCase()];
      const day = Number(md[2]);
      const year = md[3] ? Number(md[3]) : mon === 12 ? Number(anchor.slice(0, 4)) : 2027;
      if (mon && day >= 1 && day <= daysInMonth(year, mon)) {
        const candidate = `${year}-${pad2(mon)}-${pad2(day)}`;
        if (isValidPlannerDateStr(candidate)) return candidate;
      }
    }
    const slash = prompt.match(/\b(\d{1,2})\/(\d{1,2})\b/);
    if (slash) {
      const mon = Number(slash[1]);
      const day = Number(slash[2]);
      const year = mon === 12 ? Number(anchor.slice(0, 4)) : 2027;
      if (mon >= 1 && mon <= 12 && day >= 1 && day <= daysInMonth(year, mon)) {
        const candidate = `${year}-${pad2(mon)}-${pad2(day)}`;
        if (isValidPlannerDateStr(candidate)) return candidate;
      }
    }
    return isValidPlannerDateStr(anchor) ? anchor : "2026-12-31";
  }

  function extractMonthRef(prompt, fallbackMonth) {
    const lower = prompt.toLowerCase();
    for (const [k, m] of Object.entries(MONTH_NAMES)) {
      if (new RegExp(`\\b${k}\\b`, "i").test(lower)) {
        const year = m === 12 && /2026|'26/.test(lower) ? 2026 : 2027;
        return { year, month: m };
      }
    }
    const m = fallbackMonth || 2;
    return { year: 2027, month: m };
  }

  function findProjectInPrompt(store, prompt, selectedProjectId) {
    const lower = prompt.toLowerCase();
    for (const p of store.projects) {
      if (new RegExp(`\\b${p.code}\\b`, "i").test(prompt) || lower.includes(p.name.toLowerCase())) {
        return p;
      }
    }
    return selectedProjectId ? store.projects.find((p) => p.id === selectedProjectId) || null : null;
  }

  function recordAgentTurn(store, prompt, res) {
    const ts = nowIso();
    store.agent_messages.push({
      id: uid(),
      role: "user",
      content: prompt,
      intent: null,
      cards_json: null,
      created_at: ts,
    });
    store.agent_messages.push({
      id: uid(),
      role: "assistant",
      content: res.reply,
      intent: res.intent,
      cards_json: res.cards?.length ? JSON.stringify(res.cards) : null,
      created_at: ts,
    });
    saveStore(store);
    return res;
  }

  function runDemoAgent(store, body) {
    const prompt = String(body.prompt || "").trim();
    const lower = prompt.toLowerCase();
    const anchor = isValidPlannerDateStr(body.selected_date) ? body.selected_date : "2026-12-31";
    const proj = findProjectInPrompt(store, prompt, body.selected_project_id);

    // 1. Holidays
    if (lower.includes("holiday")) {
      const { year, month } = extractMonthRef(prompt, body.calendar_month || 2);
      const hols = holidaysForYearMonth(year, month);
      return recordAgentTurn(store, prompt, {
        intent: "query_holidays",
        mutated: false,
        reply: hols.length
          ? `Found **${hols.length} holiday(s)** in ${year}-${pad2(month)}.`
          : `No public holidays in ${year}-${pad2(month)}.`,
        cards: hols.map((h) => ({
          kind: "holiday",
          title: h.name,
          subtitle: h.is_substitute ? `${h.date} · Substitute Holiday` : h.date,
          badge: "Holiday",
          color: "#fb7185",
          date: h.date,
          project_id: null,
          progress: null,
          prompt_action: null,
        })),
        actions: [{ type: "SwitchView", view: "calendar" }, { type: "FocusMonth", year, month }],
        suggestions: ["Recommend free weekdays in February", "Show upcoming milestones", "Briefing on all projects"],
      });
    }

    // 2. Free weekdays
    if (lower.includes("free") && (lower.includes("weekday") || lower.includes("slot") || lower.includes("day"))) {
      const { year, month } = extractMonthRef(prompt, body.calendar_month || 2);
      const prefix = `${year}-${pad2(month)}-`;
      const holDates = new Set(holidaysForYearMonth(year, month).map((h) => h.date));
      const busyDates = new Set(store.plans.filter((p) => p.date.startsWith(prefix)).map((p) => p.date));
      const totalDays = daysInMonth(year, month);
      const free = [];
      for (let d = 1; d <= totalDays && free.length < 5; d++) {
        const ds = `${prefix}${pad2(d)}`;
        const wd = new Date(Date.UTC(year, month - 1, d)).getUTCDay();
        if (wd >= 1 && wd <= 5 && !holDates.has(ds) && !busyDates.has(ds)) {
          free.push(ds);
        }
      }
      return recordAgentTurn(store, prompt, {
        intent: "free_slots",
        mutated: false,
        reply: free.length
          ? `Here are **${free.length} open weekdays** in ${year}-${pad2(month)} (excluding holidays & scheduled plans).`
          : `No open weekdays found in ${year}-${pad2(month)}.`,
        cards: free.map((ds) => ({
          kind: "slot",
          title: ds,
          subtitle: "Open weekday — click to view on calendar",
          badge: "Open",
          color: "#34d399",
          date: ds,
          project_id: null,
          progress: null,
          prompt_action: null,
        })),
        actions: [{ type: "SwitchView", view: "calendar" }, { type: "FocusMonth", year, month }],
        suggestions: ["Show February holidays", "Briefing on all projects"],
      });
    }

    // 3. Search
    if (lower.startsWith("search") || lower.includes("find ")) {
      const kw = prompt.replace(/^(search|find)\s*:?\s*/i, "").trim();
      const hits = sortPlans(
        store.plans.filter(
          (p) =>
            p.title.toLowerCase().includes(kw.toLowerCase()) ||
            (p.note && p.note.toLowerCase().includes(kw.toLowerCase()))
        )
      ).slice(0, 8);
      return recordAgentTurn(store, prompt, {
        intent: "search_plans",
        mutated: false,
        reply: hits.length
          ? `Found **${hits.length} plan(s)** matching \`${kw}\`.`
          : `No plans matched \`${kw}\`.`,
        cards: hits.map((pl) => {
          const lp = store.projects.find((pr) => pr.id === pl.project_id);
          return {
            kind: pl.is_milestone ? "milestone" : "plan",
            title: (pl.is_milestone ? "★ " : "") + pl.title,
            subtitle: `${pl.date}${lp ? ` · [${lp.code}]` : ""} · ${pl.status}`,
            badge: pl.is_milestone ? "Milestone" : pl.status,
            color: lp?.color || "#38bdf8",
            date: pl.date,
            project_id: pl.project_id,
            progress: null,
            prompt_action: null,
          };
        }),
        actions: [],
        suggestions: ["Show upcoming milestones", "Briefing on all projects"],
      });
    }

    // 4. Push / Shift month plans
    if (lower.includes("push") || lower.includes("shift") || lower.includes("move")) {
      const { year, month } = extractMonthRef(prompt, body.calendar_month || 3);
      const prefix = `${year}-${pad2(month)}-`;
      const weekMatch = prompt.match(/(\d+)\s*(w|week|weeks)/i);
      const dayMatch = prompt.match(/(\d+)\s*(d|day|days)/i);
      const delta = weekMatch ? Number(weekMatch[1]) * 7 : dayMatch ? Number(dayMatch[1]) : 7;
      const signed = lower.includes("back") || lower.includes("later") || !lower.includes("earlier") ? delta : -delta;
      const targets = store.plans.filter((p) => p.date.startsWith(prefix));
      targets.forEach((p) => {
        p.date = addDaysStr(p.date, signed);
      });
      saveStore(store);
      return recordAgentTurn(store, prompt, {
        intent: "batch_shift_plans",
        mutated: targets.length > 0,
        reply: targets.length
          ? `Shifted **${targets.length} task(s)** in ${year}-${pad2(month)} by **${signed} day(s)** (saved to browser demo).`
          : `No tasks found in ${year}-${pad2(month)} to shift.`,
        cards: targets.slice(0, 4).map((pl) => ({
          kind: "plan",
          title: pl.title,
          subtitle: `${pl.date} · ${pl.status}`,
          badge: pl.status,
          color: "#38bdf8",
          date: pl.date,
          project_id: pl.project_id,
          progress: null,
          prompt_action: null,
        })),
        actions: [{ type: "SwitchView", view: "calendar" }, { type: "FocusMonth", year, month }],
        suggestions: ["Briefing on all projects", "Show upcoming milestones"],
      });
    }

    // 5. Add / Create / Schedule plan or milestone
    if (/^(add|create|schedule|plan)\b/i.test(lower) || lower.includes("milestone") && (lower.includes("add") || lower.includes("create"))) {
      const isMilestone = lower.includes("milestone");
      const timesMatch = prompt.match(/\b(\d+)\s*times?\b/i);
      const repeat = lower.includes("weekly")
        ? "Weekly"
        : lower.includes("biweekly")
        ? "Biweekly"
        : lower.includes("monthly")
        ? "Monthly"
        : "None";
      const repeatCount = timesMatch ? Number(timesMatch[1]) : repeat !== "None" ? 4 : 1;
      const dateStr = parsePromptDate(prompt, anchor);

      let title = prompt
        .replace(/^(add|create|schedule|plan)\s+/i, "")
        .replace(/\bmilestone\b/gi, "")
        .replace(/\bweekly\b|\bbiweekly\b|\bmonthly\b/gi, "")
        .replace(/\b\d+\s*times?\b/gi, "")
        .replace(/\b(starting|on)\s+(202[67]-\d{1,2}-\d{1,2}|(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\s+\d{1,2}(?:,?\s*202[67])?|\d{1,2}\/\d{1,2})/gi, "")
        .replace(/\bfor\s+[A-Za-z0-9_-]{2,8}\b/gi, "")
        .replace(/\s{2,}/g, " ")
        .trim();
      if (!title) title = isMilestone ? "New Demo Milestone" : "New Demo Task";

      const dates = expandDates(dateStr, repeat, repeatCount);
      const created = dates.map((d, idx) => {
        const suffix = dates.length > 1 ? ` (${idx + 1}/${dates.length})` : "";
        const rec = {
          id: uid(),
          date: d,
          title: `${title}${suffix}`,
          category: "Dev",
          status: "Planned",
          priority: isMilestone ? "High" : "Medium",
          is_milestone: isMilestone,
          project_id: proj ? proj.id : null,
          note: "Created via Blue Hat Demo Agent",
          created_at: nowIso(),
        };
        store.plans.push(rec);
        return rec;
      });
      saveStore(store);

      const first = created[0];
      const yr = Number(first.date.slice(0, 4));
      const mo = Number(first.date.slice(5, 7));
      return recordAgentTurn(store, prompt, {
        intent: "create_plan",
        mutated: true,
        reply: created.length > 1
          ? `Scheduled **${created.length} recurring tasks** for **${title}** starting **${first.date}**.`
          : `Added ${isMilestone ? "**★ milestone**" : "task"} **${first.title}** on **${first.date}**${proj ? ` under [${proj.code}]` : ""}.`,
        cards: created.slice(0, 4).map((pl) => ({
          kind: pl.is_milestone ? "milestone" : "plan",
          title: (pl.is_milestone ? "★ " : "") + pl.title,
          subtitle: `${pl.date}${proj ? ` · [${proj.code}]` : ""} · Planned`,
          badge: pl.is_milestone ? "Milestone" : "Planned",
          color: proj?.color || "#38bdf8",
          date: pl.date,
          project_id: pl.project_id,
          progress: null,
          prompt_action: null,
        })),
        actions: [{ type: "FocusDate", year: yr, month: mo, date: first.date }],
        suggestions: ["Briefing on all projects", "Show upcoming milestones"],
      });
    }

    // 6. Milestones list
    if (lower.includes("milestone")) {
      const ms = sortPlans(store.plans.filter((p) => p.is_milestone));
      return recordAgentTurn(store, prompt, {
        intent: "list_milestones",
        mutated: false,
        reply: `Tracking **${ms.length} milestones** across the workspace (${ms.filter((m) => m.status === "Done").length} completed).`,
        cards: ms.slice(0, 6).map((m) => {
          const lp = store.projects.find((p) => p.id === m.project_id);
          return {
            kind: "milestone",
            title: `★ ${m.title}`,
            subtitle: `${m.date}${lp ? ` · [${lp.code}]` : ""} · ${m.status}`,
            badge: m.status,
            color: lp?.color || "#fbbf24",
            date: m.date,
            project_id: m.project_id,
            progress: null,
            prompt_action: null,
          };
        }),
        actions: [],
        suggestions: ["Briefing on all projects", "Recommend free weekdays in February"],
      });
    }

    // 7. Update goal progress
    const pctMatch = prompt.match(/(\d{1,3})\s*%/);
    if (pctMatch && lower.includes("goal")) {
      const pct = Math.max(0, Math.min(100, Number(pctMatch[1])));
      const qMatch = lower.match(/\bq([1-4])\b/);
      const targetGoal = store.goals.find((g) => {
        if (qMatch && g.quarter !== Number(qMatch[1])) return false;
        if (proj && g.project_id !== proj.id) return false;
        return true;
      }) || store.goals[0];
      if (targetGoal) {
        targetGoal.progress = pct;
        saveStore(store);
        return recordAgentTurn(store, prompt, {
          intent: "update_goal",
          mutated: true,
          reply: `Updated goal **${targetGoal.title}** progress to **${pct}%**.`,
          cards: [{
            kind: "goal",
            title: targetGoal.title,
            subtitle: `Progress updated to ${pct}%`,
            badge: `${pct}%`,
            color: proj?.color || "#818cf8",
            date: null,
            project_id: targetGoal.project_id,
            progress: pct,
            prompt_action: null,
          }],
          actions: [{ type: "SwitchView", view: "roadmap" }],
          suggestions: ["Briefing on all projects", "Show upcoming milestones"],
        });
      }
    }

    // 8. Help
    if (lower === "help" || lower.includes("what can you do")) {
      return recordAgentTurn(store, prompt, {
        intent: "help",
        mutated: false,
        reply: "**Blue Hat Agent Commands (Static Demo)**:\n- `Add milestone Final Review for BSH on March 20`\n- `Add weekly standup 4 times for BSH starting Jan 5`\n- `Push all March plans back 1 week`\n- `Recommend free weekdays in February`\n- `Show February holidays` · `Search: Demo` · `Set Q1 goal progress to 90%`",
        cards: [],
        actions: [],
        suggestions: [
          "Add milestone Final Review for BSH on March 20",
          "Recommend free weekdays in February",
          "Briefing on all projects",
        ],
      });
    }

    // 9. Briefing fallback
    const targetProjects = proj && lower.includes("brief") && !lower.includes("all") ? [proj] : store.projects;
    const overviews = targetProjects.map((p) => buildProjectOverview(store, p));
    const sum = computeSummary(store);
    return recordAgentTurn(store, prompt, {
      intent: proj ? "project_briefing" : "overall_briefing",
      mutated: false,
      reply: `**Blue Santa hat Demo Overview**: ${sum.total_projects} projects, ${sum.done_count}/${sum.total_plans} tasks done, and **${sum.avg_goal_progress}%** avg goal progress. Click any card below to inspect!`,
      cards: overviews.map((ov) => ({
        kind: "project",
        title: `[${ov.code}] ${ov.name}`,
        subtitle: `Tasks ${ov.done_count}/${ov.total_plans} done · ★ Milestones ${ov.done_milestone_count}/${ov.milestone_count}`,
        badge: `${ov.completion_rate}%`,
        color: ov.color,
        date: ov.target_date,
        project_id: ov.id,
        progress: ov.completion_rate,
        prompt_action: null,
      })),
      actions: proj ? [{ type: "FocusProject", project_id: proj.id }, { type: "SwitchView", view: "projects" }] : [],
      suggestions: [
        "Add milestone Final Review for BSH on March 20",
        "Recommend free weekdays in February",
        "Show February holidays",
      ],
    });
  }

  function buildIcs(store, params) {
    const pid = params.get("project_id");
    const msOnly = params.get("milestone_only") === "true";
    const filtered = sortPlans(store.plans).filter(
      (p) => (!pid || p.project_id === pid) && (!msOnly || p.is_milestone)
    );
    const lines = [
      "BEGIN:VCALENDAR",
      "VERSION:2.0",
      "PRODID:-//Blue Santa hat//hack-mas 2026 Static Demo//EN",
      "X-WR-CALNAME:Blue Santa hat 2026-2027",
    ];
    for (const p of filtered) {
      const ymd = p.date.replaceAll("-", "");
      const status = p.status === "Done" ? "COMPLETED" : p.status === "InProgress" ? "IN-PROCESS" : "CONFIRMED";
      lines.push(
        "BEGIN:VEVENT",
        `UID:${p.id}@blue-santa-hat.local`,
        `DTSTART;VALUE=DATE:${ymd}`,
        `SUMMARY:${p.is_milestone ? "★ " : ""}${p.title}`,
        `DESCRIPTION:${(p.note || "").replace(/\n/g, "\\n")}`,
        `CATEGORIES:${p.category}`,
        `STATUS:${status}`,
        "END:VEVENT"
      );
    }
    lines.push("END:VCALENDAR");
    return lines.join("\r\n");
  }

  window.BlueHatDemo = {
    reset() {
      const fresh = createSeedStore();
      saveStore(fresh);
      return fresh;
    },

    async handleRequest(url, options = {}) {
      const store = loadStore();
      const method = (options.method || "GET").toUpperCase();
      const parsed = new URL(url, window.location.origin);
      const path = parsed.pathname;
      const body = options.body ? JSON.parse(options.body) : null;

      if (path === "/api/auth/status") {
        return { data: { auth_enabled: false, authenticated: true }, headers: new Headers() };
      }
      if (path === "/api/config") {
        return { data: { auth_enabled: false, llm_mode: "demo-browser" }, headers: new Headers() };
      }
      if (path === "/api/2027/summary" || path === "/api/summary") {
        return { data: computeSummary(store), headers: new Headers() };
      }
      if (path === "/api/projects" && method === "GET") {
        return {
          data: store.projects.map((p) => buildProjectOverview(store, p)),
          headers: new Headers(),
        };
      }
      if (path === "/api/projects" && method === "POST") {
        const proj = {
          id: uid(),
          name: body.name,
          code: String(body.code || "PROJ").toUpperCase().slice(0, 8),
          color: body.color || "#38bdf8",
          status: body.status || "Active",
          start_date: body.start_date || null,
          target_date: body.target_date || null,
          description: body.description || "",
          created_at: nowIso(),
        };
        store.projects.push(proj);
        saveStore(store);
        return { data: buildProjectOverview(store, proj), headers: new Headers() };
      }
      if (path.startsWith("/api/projects/")) {
        const pid = path.split("/").pop();
        const idx = store.projects.findIndex((p) => p.id === pid);
        if (idx < 0) throw new Error("Project not found.");
        if (method === "GET") {
          return {
            data: {
              overview: buildProjectOverview(store, store.projects[idx]),
              plans: sortPlans(store.plans.filter((pl) => pl.project_id === pid)),
              goals: store.goals.filter((g) => g.project_id === pid),
            },
            headers: new Headers(),
          };
        }
        if (method === "PUT") {
          Object.assign(store.projects[idx], {
            name: body.name ?? store.projects[idx].name,
            code: body.code ? String(body.code).toUpperCase().slice(0, 8) : store.projects[idx].code,
            color: body.color ?? store.projects[idx].color,
            status: body.status ?? store.projects[idx].status,
            start_date: body.start_date !== undefined ? body.start_date : store.projects[idx].start_date,
            target_date: body.target_date !== undefined ? body.target_date : store.projects[idx].target_date,
            description: body.description ?? store.projects[idx].description,
          });
          saveStore(store);
          return { data: buildProjectOverview(store, store.projects[idx]), headers: new Headers() };
        }
        if (method === "DELETE") {
          store.projects.splice(idx, 1);
          store.plans.forEach((pl) => {
            if (pl.project_id === pid) pl.project_id = null;
          });
          store.goals.forEach((g) => {
            if (g.project_id === pid) g.project_id = null;
          });
          saveStore(store);
          return { data: null, headers: new Headers() };
        }
      }
      if (path === "/api/plans" && method === "GET") {
        return { data: sortPlans(store.plans), headers: new Headers() };
      }
      if (path === "/api/plans" && method === "POST") {
        const dates = expandDates(body.date, body.repeat, body.repeat_count);
        const created = dates.map((d, i) => {
          const suffix = dates.length > 1 ? ` (${i + 1}/${dates.length})` : "";
          const rec = {
            id: uid(),
            date: d,
            title: `${body.title}${suffix}`,
            category: body.category || "Dev",
            status: body.status || "Planned",
            priority: body.priority || "Medium",
            is_milestone: Boolean(body.is_milestone),
            project_id: body.project_id || null,
            note: body.note || "",
            created_at: nowIso(),
          };
          store.plans.push(rec);
          return rec;
        });
        saveStore(store);
        return {
          data: created[0],
          headers: new Headers({ "x-created-count": String(created.length) }),
        };
      }
      if (path.startsWith("/api/plans/") && path.endsWith("/status") && method === "PATCH") {
        const parts = path.split("/");
        const pid = parts[parts.length - 2];
        const plan = store.plans.find((p) => p.id === pid);
        if (!plan) throw new Error("Task not found.");
        plan.status = body.status;
        saveStore(store);
        return { data: plan, headers: new Headers() };
      }
      if (path.startsWith("/api/plans/")) {
        const pid = path.split("/").pop();
        const idx = store.plans.findIndex((p) => p.id === pid);
        if (idx < 0) throw new Error("Task not found.");
        if (method === "PUT") {
          Object.assign(store.plans[idx], {
            title: body.title ?? store.plans[idx].title,
            date: body.date ?? store.plans[idx].date,
            project_id: body.project_id !== undefined ? body.project_id : store.plans[idx].project_id,
            category: body.category ?? store.plans[idx].category,
            priority: body.priority ?? store.plans[idx].priority,
            status: body.status ?? store.plans[idx].status,
            is_milestone: body.is_milestone !== undefined ? Boolean(body.is_milestone) : store.plans[idx].is_milestone,
            note: body.note !== undefined ? body.note : store.plans[idx].note,
          });
          saveStore(store);
          return { data: store.plans[idx], headers: new Headers() };
        }
        if (method === "DELETE") {
          store.plans.splice(idx, 1);
          saveStore(store);
          return { data: null, headers: new Headers() };
        }
      }
      if (path.startsWith("/api/calendar/")) {
        const segs = path.split("/").filter(Boolean);
        const year = Number(segs[2]);
        const month = Number(segs[3]);
        const pid = parsed.searchParams.get("project_id");
        const msOnly = parsed.searchParams.get("milestone_only") === "true";
        const prefix = `${year}-${pad2(month)}-`;
        const plans = sortPlans(
          store.plans.filter(
            (p) =>
              p.date.startsWith(prefix) &&
              (!pid || p.project_id === pid) &&
              (!msOnly || p.is_milestone)
          )
        );
        return {
          data: {
            year,
            month,
            first_weekday: new Date(Date.UTC(year, month - 1, 1)).getUTCDay(),
            days_in_month: daysInMonth(year, month),
            holidays: holidaysForYearMonth(year, month),
            plans,
          },
          headers: new Headers(),
        };
      }
      if (path === "/api/goals" && method === "GET") {
        return { data: store.goals, headers: new Headers() };
      }
      if (path === "/api/goals" && method === "POST") {
        const g = {
          id: uid(),
          quarter: Number(body.quarter ?? 1),
          title: body.title,
          progress: Number(body.progress ?? 0),
          project_id: body.project_id || null,
          note: body.note || "",
          created_at: nowIso(),
        };
        store.goals.push(g);
        saveStore(store);
        return { data: g, headers: new Headers() };
      }
      if (path.startsWith("/api/goals/")) {
        const gid = path.split("/").pop();
        const idx = store.goals.findIndex((g) => g.id === gid);
        if (idx < 0) throw new Error("Goal not found.");
        if (method === "PUT") {
          Object.assign(store.goals[idx], {
            title: body.title ?? store.goals[idx].title,
            quarter: body.quarter !== undefined ? Number(body.quarter) : store.goals[idx].quarter,
            project_id: body.project_id !== undefined ? body.project_id : store.goals[idx].project_id,
            progress: body.progress !== undefined ? Number(body.progress) : store.goals[idx].progress,
            note: body.note !== undefined ? body.note : store.goals[idx].note,
          });
          saveStore(store);
          return { data: store.goals[idx], headers: new Headers() };
        }
        if (method === "DELETE") {
          store.goals.splice(idx, 1);
          saveStore(store);
          return { data: null, headers: new Headers() };
        }
      }
      if (path === "/api/agent/history" && method === "GET") {
        return { data: store.agent_messages, headers: new Headers() };
      }
      if (path === "/api/agent/history" && method === "DELETE") {
        store.agent_messages = [];
        saveStore(store);
        return { data: null, headers: new Headers() };
      }
      if (path === "/api/agent/assist" && method === "POST") {
        return { data: runDemoAgent(store, body), headers: new Headers() };
      }
      if (path === "/api/import/json" && method === "POST") {
        const next = {
          projects: Array.isArray(body.projects) ? body.projects : [],
          plans: Array.isArray(body.plans) ? body.plans : [],
          goals: Array.isArray(body.goals) ? body.goals : [],
          agent_messages: Array.isArray(body.agent_messages) ? body.agent_messages : [],
        };
        saveStore(next);
        return {
          data: {
            imported_projects: next.projects.length,
            imported_plans: next.plans.length,
            imported_goals: next.goals.length,
          },
          headers: new Headers(),
        };
      }

      throw new Error(`Unsupported static demo endpoint: ${method} ${path}`);
    },

    exportBlob(url) {
      const store = loadStore();
      const parsed = new URL(url, window.location.origin);
      if (parsed.pathname === "/api/export/ics") {
        return new Blob([buildIcs(store, parsed.searchParams)], {
          type: "text/calendar;charset=utf-8",
        });
      }
      if (parsed.pathname === "/api/export/json") {
        return new Blob([JSON.stringify(store, null, 2)], {
          type: "application/json;charset=utf-8",
        });
      }
      throw new Error("Unsupported export endpoint in static demo.");
    },
  };
})();
