/*
 * In-browser stand-in for the Rust server, used by the static GitHub Pages demo.
 *
 * It mirrors the API in src/handlers.rs, the data rules in src/db.rs and the natural-language
 * pipeline in src/agent.rs, so the demo answers a prompt the same way the real server does.
 * Everything is stored in this browser's localStorage only.
 */
(() => {
  const STORAGE_KEY = "blue_santa_hat_static_demo_v1";
  const APP_VERSION = "0.3.0";
  const MIN_DATE = "2026-12-01";
  const MAX_DATE = "2027-12-31";
  const TARGET_YEAR = 2027;
  const HACKMAS_YEAR = 2026;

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

  const MONTH_LABELS = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
  ];
  const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const WEEKDAY_NAMES = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

  /* ==================== PATTERNS (kept in step with src/agent.rs) ==================== */

  const MON = "january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec";
  const DAY = WEEKDAY_NAMES.join("|");
  const rx = (source, flags = "") => new RegExp(source, flags);

  const RX = {
    enMonth: rx(String.raw`\b(?<mon>${MON})\b`, "i"),
    isoDate: rx(String.raw`(?<y>202[67])[-./](?<m>1[0-2]|0?[1-9])[-./](?<d>3[01]|[12][0-9]|0?[1-9])`),
    invalidIsoHint: rx(String.raw`\b202[67][-./]\d{1,2}[-./]\d{1,2}\b`),
    enDateMd: rx(String.raw`\b(?<mon>${MON})\.?\s+(?<d>3[01]|[12][0-9]|0?[1-9])(?:st|nd|rd|th)?(?:\s*,?\s*(?<y>202[67]))?\b`, "i"),
    slashDate: rx(String.raw`(?:^|[^\d])(?<m>1[0-2]|0?[1-9])/(?<d>3[01]|[12][0-9]|0?[1-9])(?<tail>[^\d]|$)`),
    invalidSlashHint: rx(String.raw`(?:^|\s)\d{1,2}/\d{1,2}(?:\s|$)`),
    fractionUnit: rx(String.raw`^\s*(?:step|phase|quarter|part|times?|items?|x)\b`),
    monthPart: rx(String.raw`\b(?<part>early|start\s+of|mid|middle\s+of|end\s+of|late)\s+(?<mon>${MON})\b`, "i"),
    quoted: rx(String.raw`(?:^|[\s(:\[])(?:"([^"]{2,120})"|“([^”]{2,120})”|'([^']{2,120})'(?:$|[^A-Za-z0-9]))`),
    codeExplicit: rx(String.raw`\bcode\s*[:=]?\s*([a-zA-Z0-9]{2,8})\b`, "i"),
    monthRange: rx(String.raw`\b(?:from\s+)?(?<m1>${MON})\s*(?:~|-|to|through)\s*(?<m2>${MON})\b`, "i"),
    percent: rx(String.raw`(\d{1,3})\s*(%|percent)`, "i"),
    shiftAmount: rx(String.raw`\b(?<num>\d{1,3}|an?|one|two|three|four)\s*(?<unit>weeks?|days?)\b`, "i"),
    repeatCount: rx(String.raw`\b(?<n>\d{1,2})\s*(?:times?|x|weeks?|months?)\b`, "i"),
    searchPrefix: rx(String.raw`\b(?:search|find)\b(?:\s+(?:all|my|the))?(?:\s+(?:plans?|tasks?|milestones?)\b)?(?:\s+(?:for|about|with|named|containing)\b)?\s*[:=]?\s*(.+)`, "i"),
    leadingCreate: rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+|let's\s+)*(?:add|create|schedule|book|register|log|new)\b`),
    leadingChange: rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+)*(?:mark|complete|finish|delete|remove|cancel)\b`),
    leadingQuery: rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+)*(?:show|list|brief|open|what|when|which|who|how|where|check|find|search|recommend|suggest|view|display|see|go|jump|focus|summary|overview|is|are|do|does|any)\b`),
    goalCommand: rx(String.raw`^\s*(?:please\s+)?(?:add|create|new|set|update|raise|delete|remove)\s+(?:an?\s+|the\s+|my\s+)?(?:new\s+)?(?:(?:q[1-4]|annual|quarterly|202[67])\s+)*goal\b`),
    dateLike: rx(String.raw`\b(?:20\d{2}[-./]\d{1,2}[-./]\d{1,2}|(?:${MON})\.?\s+\d{1,2}(?:st|nd|rd|th)?)\b`, "i"),
    plannerYear: rx(String.raw`\b(202[67])\b`),
    everyTwoWeeks: rx(String.raw`\b(?:every\s+(?:2|two|other)\s+weeks?|bi-?weekly|fortnightly)\b`),
    everyWeekday: rx(String.raw`\bevery\s+(${DAY})s?\b`),
    onWeekday: rx(String.raw`\bon\s+(${DAY})s?\b`),
    nextThisWeekday: rx(String.raw`\b(next|this)\s+(${DAY})\b`),
    lowPriority: rx(String.raw`\b(?:low[\s-]+priority|priority\s*[:=]?\s*low|minor|optional)\b`),
    mediumPriority: rx(String.raw`\b(?:(?:medium|normal)[\s-]+priority|priority\s*[:=]?\s*(?:medium|normal))\b`),
    highPriority: rx(String.raw`\b(?:high[\s-]+priority|priority\s*[:=]?\s*high|urgent|critical)\b`),
    planningStatus: rx(String.raw`\b(?:in|as|status)\s*[:=]?\s*planning\b|\(planning\)`),
  };

  const STRIP_PLAN = [
    rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+|let's\s+)*(?:add|create|schedule|register|book|log|new)(?:\s+|$)(?:an?\s+|the\s+)?(?:new\s+)?(?:(?:(?:urgent|critical|(?:high|medium|normal|low)[\s-]+priority)\s+)?(?:plan|task|event)\b\s*[:\-]?)?`, "gi"),
    rx(String.raw`\b(?:on\s+|starting\s+|from\s+)?202[67][-./]\d{1,2}[-./]\d{1,2}\b`, "gi"),
    rx(String.raw`\b(?:on\s+|starting\s+|from\s+)?(?:${MON})\.?\s+\d{1,2}(?:st|nd|rd|th)?(?:\s*,?\s*202[67])?\b`, "gi"),
    rx(String.raw`\b(?:(?:in|at|by|on)\s+)?(?:early|start\s+of|mid|middle\s+of|end\s+of|late)\s+(?:${MON})\b`, "gi"),
    rx(String.raw`(?:^|\s)(?:on\s+)?\d{1,2}/\d{1,2}\b`, "gi"),
    rx(String.raw`\b(?:(?:on\s+|for\s+)?(?:next|this)|on|every)\s+(?:${DAY})s?\b(?:\s*\d{1,2}\s*(?:times?|weeks?|months?)\b)?`, "gi"),
    rx(String.raw`\b(?:on\s+)?(?:the\s+)?day\s+after\s+tomorrow\b`, "gi"),
    rx(String.raw`\b(?:on\s+)?(?:tomorrow|today|yesterday|selected\s+date)\b`, "gi"),
    rx(String.raw`\b(?:every\s+(?:2|two|other)\s+weeks?|every\s+week|weekly|bi-?weekly|fortnightly|every\s+month|monthly)\b(?:\s*(?:for\s+)?\d{1,2}\s*(?:times?|weeks?|months?)\b)?`, "gi"),
    rx(String.raw`\b\d{1,2}\s*(?:times?|x)\b`, "gi"),
    rx(String.raw`\b(?:key\s+)?milestone\b`, "gi"),
    rx(String.raw`\b(?:for|to|in|into)\s+(?:(?:the\s+)?(?:current|this)\s+)?project\b`, "gi"),
    rx(String.raw`^\s*(?:as\s+an?\s+)?(?:general\s+task|no\s+project|personal\s+only)\b(?:\s+task\b)?\s*[:\-]?`, "gi"),
    rx(String.raw`\b(?:(?:with|at)\s+)?(?:urgent|critical|high|medium|normal|low)[\s-]+priority\b`, "gi"),
    rx(String.raw`\bpriority\s*[:=]?\s*(?:high|medium|normal|low)\b`, "gi"),
    rx(String.raw`\b(?:as\s+done|as\s+in\s+progress|as\s+planned)\b`, "gi"),
  ];

  const STRIP_PROJECT = [
    rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+)*(?:create|add|new|start)\s+(?:an?\s+|the\s+)?(?:new\s+)?(?:(?:blue|purple|indigo|green|mint|emerald|gold|amber|yellow|pink|red|rose)\s+)?project\b(?:\s+(?:called|named|titled)\b)?\s*[:=]?`, "gi"),
    rx(String.raw`\(\s*code\s*[:=]?\s*[a-zA-Z0-9]{2,8}\s*\)`, "gi"),
    rx(String.raw`\b(?:with\s+)?code\s*[:=]?\s*[a-zA-Z0-9]{2,8}\b`, "gi"),
    rx(String.raw`\b(?:(?:from|starting|to|until|through|by)\s+)?202[67][-./]\d{1,2}[-./]\d{1,2}\b`, "gi"),
    rx(String.raw`\b(?:(?:from|starting|to|until|through|by)\s+)?(?:${MON})\.?\s+\d{1,2}(?:st|nd|rd|th)?(?:\s*,?\s*202[67])?\b`, "gi"),
    rx(String.raw`\b(?:from\s+)?(?:${MON})\s*(?:~|-|to|through)\s*(?:${MON})\b`, "gi"),
    rx(String.raw`\(planning\)|\b(?:in|as|status)\s*[:=]?\s*planning\b`, "gi"),
    rx(String.raw`\(?\bon\s?hold\b\)?`, "gi"),
    rx(String.raw`\b(?:in|with|colou?r)\s*[:=]?\s*(?:an?\s+)?(?:blue|purple|indigo|green|mint|emerald|gold|amber|yellow|pink|red|rose)\b(?:\s+colou?r\b)?`, "gi"),
    rx(String.raw`\b(?:(?:for|in|during)\s+)?(?:H1|H2|Q[1-4])\b`, "gi"),
  ];

  const STRIP_GOAL = [
    rx(String.raw`^\s*(?:please\s+|can\s+you\s+|could\s+you\s+)*(?:add|create|new|set|update)\b(?:\s+(?:an?|the|my)\b)?(?:\s+new\b)?`, "gi"),
    rx(String.raw`\b(?:(?:for|in|by|during)\s+)?Q[1-4]\b(?:\s*goal\b)?`, "gi"),
    rx(String.raw`\b(?:annual|quarterly)\s+goal\b`, "gi"),
    rx(String.raw`^\s*goal\b`, "gi"),
    rx(String.raw`\b(?:(?:at|with|to)\s+)?\d{1,3}\s*(?:%|percent\b)(?:\s+progress\b)?`, "gi"),
  ];

  /* ==================== DATES ==================== */

  const chars = (s) => Array.from(s);
  const pad2 = (n) => String(n).padStart(2, "0");
  const monthLabel = (m) => MONTH_LABELS[m - 1] || "Month";
  const monthNumber = (name) => MONTH_LABELS.findIndex((m) => m.toLowerCase().startsWith(name.toLowerCase().slice(0, 3))) + 1;
  const yearOf = (d) => Number(d.slice(0, 4));
  const monthOf = (d) => Number(d.slice(5, 7));
  const dayOf = (d) => Number(d.slice(8, 10));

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

  function daysInMonth(year, month) {
    return new Date(Date.UTC(year, month, 0)).getUTCDate();
  }

  /** "YYYY-MM-DD", or null when the calendar has no such day. */
  function makeDate(y, m, d) {
    if (m < 1 || m > 12 || d < 1 || d > daysInMonth(y, m)) return null;
    return `${y}-${pad2(m)}-${pad2(d)}`;
  }

  function isCalendarDate(value) {
    const parts = typeof value === "string" && value.match(/^(\d{4})-(\d{2})-(\d{2})$/);
    return Boolean(parts) && makeDate(Number(parts[1]), Number(parts[2]), Number(parts[3])) === value;
  }

  function isPlannerDate(value) {
    return isCalendarDate(value) && value >= MIN_DATE && value <= MAX_DATE;
  }

  function clampDate(d) {
    if (d < MIN_DATE) return MIN_DATE;
    return d > MAX_DATE ? MAX_DATE : d;
  }

  function addDays(dateStr, delta) {
    return new Date(Date.UTC(yearOf(dateStr), monthOf(dateStr) - 1, dayOf(dateStr) + delta))
      .toISOString()
      .slice(0, 10);
  }

  /** 0 = Sunday. */
  function weekdayOf(dateStr) {
    return new Date(`${dateStr}T00:00:00Z`).getUTCDay();
  }

  const mondayIndex = (dateStr) => (weekdayOf(dateStr) + 6) % 7;

  function holidays2027() {
    return HOLIDAYS_2027.map(([m, d, name, isSubstitute]) => ({
      date: `2027-${pad2(m)}-${pad2(d)}`,
      name,
      is_substitute: isSubstitute,
    }));
  }

  function holidaysForYearMonth(year, month) {
    if (year === HACKMAS_YEAR && month === 12) {
      return [{ date: "2026-12-25", name: "Christmas Day", is_substitute: false }];
    }
    return year === TARGET_YEAR ? holidays2027().filter((h) => monthOf(h.date) === month) : [];
  }

  /** Dates of a recurring plan, up to 24, dropping the ones past December 2027. */
  function expandDates(start, repeat, count) {
    if (!repeat || repeat === "None") return [start];
    const fallback = repeat === "Monthly" ? 12 : 4;
    const limit = Math.max(1, Math.min(24, Number.isInteger(count) ? count : fallback));
    const dates = [];
    for (let i = 0; i < limit; i++) {
      let next;
      if (repeat === "Monthly") {
        const index = yearOf(start) * 12 + monthOf(start) - 1 + i;
        const y = Math.floor(index / 12);
        const m = (index % 12) + 1;
        next = makeDate(y, m, Math.min(dayOf(start), daysInMonth(y, m)));
      } else {
        next = addDays(start, (repeat === "Biweekly" ? 14 : 7) * i);
      }
      if (next && next <= MAX_DATE) dates.push(next);
    }
    return dates.length ? dates : [start];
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

  /* ==================== STORE ==================== */

  // Private windows can block localStorage; the demo then keeps its data until the tab is closed.
  let memoryStore = null;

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
      // Storage is blocked or damaged: use the in-memory copy or start again from the seed.
    }
    if (memoryStore) return memoryStore;
    const seeded = createSeedStore();
    saveStore(seeded);
    return seeded;
  }

  function saveStore(store) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(store));
      memoryStore = null;
    } catch {
      memoryStore = store;
    }
  }

  function sortPlans(plans) {
    return [...plans].sort(
      (a, b) => a.date.localeCompare(b.date) || Number(b.is_milestone) - Number(a.is_milestone)
    );
  }

  function sortGoals(goals) {
    return [...goals].sort((a, b) => a.quarter - b.quarter);
  }

  const publicPlan = ({ created_at, ...plan }) => plan;
  const publicGoal = ({ created_at, ...goal }) => goal;
  const publicProject = ({ created_at, ...project }) => project;

  function buildProjectOverview(store, project) {
    const linked = store.plans.filter((pl) => pl.project_id === project.id);
    const count = (test) => linked.filter(test).length;
    const total = linked.length;
    const done = count((pl) => pl.status === "Done");
    const next = [...linked]
      .sort((a, b) => a.date.localeCompare(b.date))
      .find((pl) => pl.is_milestone && pl.status !== "Done");
    return {
      ...publicProject(project),
      total_plans: total,
      planned_count: count((pl) => pl.status === "Planned"),
      in_progress_count: count((pl) => pl.status === "InProgress"),
      done_count: done,
      milestone_count: count((pl) => pl.is_milestone),
      done_milestone_count: count((pl) => pl.is_milestone && pl.status === "Done"),
      completion_rate: total > 0 ? Math.round((done / total) * 100) : project.status === "Completed" ? 100 : 0,
      next_milestone: next ? publicPlan(next) : null,
    };
  }

  const PROJECT_STATUSES = ["Active", "Planning", "OnHold", "Completed"];

  function listOverviews(store) {
    return store.projects
      .map((p) => buildProjectOverview(store, p))
      .sort(
        (a, b) =>
          PROJECT_STATUSES.indexOf(a.status) - PROJECT_STATUSES.indexOf(b.status) ||
          (a.target_date || "9999-12-31").localeCompare(b.target_date || "9999-12-31")
      );
  }

  function computeSummary(store) {
    const count = (list, test) => list.filter(test).length;
    const isDone = (p) => p.status === "Done";
    const countMonth = (year, month) => {
      const subset = store.plans.filter((p) => yearOf(p.date) === year && monthOf(p.date) === month);
      return {
        month,
        total: subset.length,
        done: count(subset, isDone),
        milestones: count(subset, (p) => p.is_milestone),
      };
    };
    const goalSum = store.goals.reduce((acc, g) => acc + g.progress, 0);
    return {
      year: TARGET_YEAR,
      total_projects: store.projects.length,
      active_projects: count(store.projects, (p) => p.status === "Active"),
      completed_projects: count(store.projects, (p) => p.status === "Completed"),
      total_plans: store.plans.length,
      planned_count: count(store.plans, (p) => p.status === "Planned"),
      in_progress_count: count(store.plans, (p) => p.status === "InProgress"),
      done_count: count(store.plans, isDone),
      total_milestones: count(store.plans, (p) => p.is_milestone),
      done_milestones: count(store.plans, (p) => p.is_milestone && isDone(p)),
      total_goals: store.goals.length,
      avg_goal_progress: store.goals.length ? Math.round((goalSum / store.goals.length) * 10) / 10 : 0,
      dec_2026: countMonth(HACKMAS_YEAR, 12),
      monthly_counts: Array.from({ length: 12 }, (_, i) => countMonth(TARGET_YEAR, i + 1)),
    };
  }

  /* ==================== AGENT: TEXT HELPERS ==================== */

  const DEFAULT_TASK_TITLE = "New Task";
  const MAX_TITLE_CHARS = 200;
  const MAX_PROJECT_NAME_CHARS = 120;

  const WORD_ENDINGS = [
    "s", "es", "d", "ed", "ing", "er", "ers", "ment", "ments", "eloper", "elopers", "elopment",
  ];
  const PROJECT_NAME_STOPWORDS = [
    "2026", "2027", "project", "system", "service", "dev", "design", "work", "study", "personal",
    "plan", "task", "goal", "milestone", "beta", "test", "winter", "summer", "spring", "fall",
    "sprint", "series",
  ];
  const GOAL_MATCH_STOPWORDS = [
    "goal", "progress", "update", "set", "raise", "delete", "remove", "quarter", "annual", "to", "for",
  ];
  const PLAN_MATCH_STOPWORDS = [
    "mark", "complete", "completed", "done", "delete", "remove", "cancel", "task", "tasks", "plan",
    "status", "as", "to", "set", "in", "progress", "planned", "finish", "please", "milestone",
    "the", "an", "my", "on", "for", "of", "at", "and", "from", "with", "is", "it", "project",
  ];
  const HOLIDAY_ALIASES = [
    ["lunar new year", 2, 7],
    ["new year's eve", 12, 31],
    ["new year", 1, 1],
    ["independence movement", 3, 1],
    ["children's day", 5, 5],
    ["buddha's birthday", 5, 13],
    ["memorial day", 6, 6],
    ["liberation day", 8, 15],
    ["chuseok", 9, 15],
    ["national foundation", 10, 3],
    ["hangul day", 10, 9],
    ["christmas eve", 12, 24],
    ["christmas", 12, 25],
  ];
  const CATEGORIES = [
    ["Dev", ["dev", "code", "coding", "api", "server", "deploy", "release", "bug", "refactor", "test", "standup", "sprint", "build", "hack"]],
    ["Design", ["design", "spec", "wireframe", "roadmap", "kickoff", "ui", "ux"]],
    ["Study", ["study", "learn", "read", "article", "blog", "research", "course"]],
    ["Work", ["work", "meeting", "demo", "review", "retro", "sync", "pitch", "submission", "audit"]],
    ["Personal", ["personal", "family", "workout", "rest", "party", "holiday", "volunteer"]],
  ];
  const COLORS = [
    ["#818cf8", ["purple", "indigo"]],
    ["#34d399", ["green", "mint", "emerald"]],
    ["#fbbf24", ["gold", "yellow", "amber"]],
    ["#f472b6", ["pink"]],
    ["#fb7185", ["red", "rose"]],
  ];
  const QUARTERS = {
    0: ["2027-01-01", "2027-12-31"],
    1: ["2027-01-01", "2027-03-31"],
    2: ["2027-04-01", "2027-06-30"],
    3: ["2027-07-01", "2027-09-30"],
    4: ["2027-10-01", "2027-12-31"],
  };

  const containsAny = (text, words) => words.some((w) => text.includes(w));
  const splitWords = (text) => text.split(/[^\p{L}\p{N}]+/u);
  const splitSpaces = (text) => text.split(/\s+/).filter(Boolean);
  const allMatches = (re, text) => [...text.matchAll(new RegExp(re.source, `${re.flags}g`))];
  const quarterLabel = (q) => (q === 0 ? "Annual" : `Q${q}`);
  const statusLabel = (s) => (s === "InProgress" ? "In Progress" : s);

  /** Whole-word test: "ui" matches "UI polish" but never "build". */
  function hasToken(haystack, needle) {
    if (!needle) return false;
    const ascii = /^[\x00-\x7f]*$/.test(needle);
    for (let i = haystack.indexOf(needle); i >= 0; i = haystack.indexOf(needle, i + needle.length)) {
      const before = haystack.slice(0, i);
      const after = haystack.slice(i + needle.length);
      if (ascii) {
        if (!/[a-z0-9]$/i.test(before) && !/^[a-z0-9]/i.test(after)) return true;
      } else if (!/[\p{L}\p{N}]$/u.test(before)) {
        return true;
      }
    }
    return false;
  }

  const hasWord = (text, words) => words.some((w) => hasToken(text, w));

  /** Whole-word test that also accepts common endings: "test" -> "testing", but not "latest". */
  function hasStem(text, stems) {
    return splitWords(text).some((word) =>
      stems.some((stem) => {
        if (!word.startsWith(stem)) return false;
        const rest = word.slice(stem.length);
        return rest === "" || WORD_ENDINGS.includes(rest);
      })
    );
  }

  /* ==================== AGENT: INTENT TESTS ==================== */

  function isHelpPrompt(lower) {
    const greeting =
      hasWord(lower, ["help", "hello", "hi", "hey"]) ||
      containsAny(lower, ["what can you do", "how to use", "merry christmas", "happy new year", "happy holidays"]);
    return (
      greeting &&
      !hasWord(lower, [
        "add", "create", "schedule", "show", "recommend", "search", "find", "push", "shift",
        "move", "mark", "complete", "finish", "delete", "remove", "cancel", "set",
      ]) &&
      !RX.enDateMd.test(lower) &&
      !RX.isoDate.test(lower)
    );
  }

  function isBatchShiftPrompt(lower) {
    return (
      hasStem(lower, ["shift", "push", "postpone", "delay", "move"]) &&
      RX.shiftAmount.test(lower) &&
      !RX.leadingCreate.test(lower)
    );
  }

  function isSearchPrompt(lower) {
    if (RX.leadingCreate.test(lower) || hasWord(lower, ["add", "create"])) return false;
    return (
      hasWord(lower, ["search"]) ||
      containsAny(lower, ["find:", "find plans", "find tasks"]) ||
      (lower.trimStart().startsWith("find ") && !hasWord(lower, ["free", "open", "available"]))
    );
  }

  function isCreateProjectPrompt(lower, raw) {
    return (
      hasWord(lower, ["project"]) &&
      hasWord(lower, ["create", "add", "new"]) &&
      !hasStem(lower, ["task", "plan", "milestone", "goal", "meeting", "standup"]) &&
      !lower.includes("for project") &&
      !lower.includes("to project") &&
      !raw.includes("[")
    );
  }

  function isGoalMutationPrompt(lower) {
    if (RX.goalCommand.test(lower)) return true;
    const goalWord = hasStem(lower, ["goal"]);
    const context = goalWord || hasWord(lower, ["q1", "q2", "q3", "q4"]);
    const action =
      (goalWord && hasWord(lower, ["delete", "remove"])) ||
      hasWord(lower, ["add", "create", "update", "set", "raise"]) ||
      RX.percent.test(lower);
    return context && action && !hasStem(lower, ["task", "plan", "milestone"]);
  }

  function isPlanStatusOrDeletePrompt(lower) {
    if (RX.leadingCreate.test(lower) || hasWord(lower, ["add", "create", "schedule"])) return false;
    if (hasStem(lower, ["goal"]) && !hasStem(lower, ["plan", "task", "milestone"])) return false;
    return (
      hasWord(lower, ["mark", "complete", "finish", "delete", "remove", "cancel"]) ||
      lower.includes("set status")
    );
  }

  function isFreeSlotPrompt(lower) {
    return (
      containsAny(lower, [
        "free slot", "free weekday", "free day", "open weekday", "open day", "available day",
        "available weekday",
      ]) ||
      (hasWord(lower, ["recommend", "suggest"]) && !RX.leadingCreate.test(lower))
    );
  }

  function isHolidayPrompt(lower) {
    return (
      hasWord(lower, ["holiday", "holidays"]) &&
      !RX.leadingCreate.test(lower) &&
      !hasWord(lower, ["add", "create"])
    );
  }

  function isCreatePlanPrompt(raw, lower) {
    if (RX.leadingCreate.test(lower)) return true;
    if (RX.leadingQuery.test(lower)) return false;
    if (containsAny(lower, ["add ", "create ", "schedule ", "book "])) return true;
    if (
      raw.trimEnd().endsWith("?") ||
      hasWord(lower, ["show", "briefing", "recommend", "summary", "overview", "calendar"])
    ) {
      return false;
    }
    // "Team dinner March 5" creates a task; a bare "March 5" only moves the calendar.
    return parseDates(raw, "2027-01-01").length > 0 && cleanPlanTitle(raw, null) !== DEFAULT_TASK_TITLE;
  }

  function isBriefingPrompt(lower, projects) {
    if (containsAny(lower, ["briefing", "summary", "overview", "upcoming milestone", "all projects", "project status"])) {
      return true;
    }
    return (
      Boolean(findProject(lower, projects)) &&
      !extractMonth(lower) &&
      hasWord(lower, ["show", "open", "status", "detail", "details", "brief"])
    );
  }

  function isCalendarPrompt(raw, lower) {
    return (
      Boolean(extractMonth(lower)) ||
      parseDates(raw, "2027-01-01").length > 0 ||
      containsAny(lower, [
        "calendar", "roadmap", "goals", "milestone", "hack-mas", "next month", "last month",
        "prev month", "previous month", "this month",
      ])
    );
  }

  /* ==================== AGENT: DATE & ENTITY EXTRACTION ==================== */

  function extractMonth(text) {
    const m = text.match(RX.enMonth);
    return m ? monthNumber(m.groups.mon) : 0;
  }

  const inferYear = (month, anchor) => (month === 12 ? yearOf(anchor) : TARGET_YEAR);

  /** The month before/after the anchor named by "next month" / "last month", kept inside the planner. */
  function relativeMonth(lower, anchor) {
    let step = 0;
    if (lower.includes("next month")) step = 1;
    else if (containsAny(lower, ["prev month", "previous month", "last month"])) step = -1;
    if (!step) return null;
    const index = Math.max(
      HACKMAS_YEAR * 12 + 11,
      Math.min(TARGET_YEAR * 12 + 11, yearOf(anchor) * 12 + monthOf(anchor) - 1 + step)
    );
    return { year: Math.floor(index / 12), month: (index % 12) + 1 };
  }

  /** The month a prompt talks about. Only December exists in 2026, so "2026" always means it. */
  function resolveMonth(lower, anchor) {
    const month = extractMonth(lower);
    const explicit = lower.match(RX.plannerYear);
    const year = explicit ? Number(explicit[1]) : 0;
    if (year === HACKMAS_YEAR) return { year: HACKMAS_YEAR, month: 12 };
    if (month) {
      if (year) return { year, month };
      if (month === 12 && lower.includes("hack-mas")) return { year: HACKMAS_YEAR, month: 12 };
      return { year: inferYear(month, anchor), month };
    }
    return relativeMonth(lower, anchor);
  }

  function parseRelativeWeekday(lower, anchor) {
    // "on Friday" / "every Friday": the first one on or after the anchor.
    const named = lower.match(RX.everyWeekday) || lower.match(RX.onWeekday);
    if (named) {
      const ahead = (WEEKDAY_NAMES.indexOf(named[1]) - mondayIndex(anchor) + 7) % 7;
      return clampDate(addDays(anchor, ahead));
    }
    const m = lower.match(RX.nextThisWeekday);
    if (!m) return null;
    const monday = addDays(anchor, -mondayIndex(anchor));
    return clampDate(addDays(monday, (m[1] === "next" ? 7 : 0) + WEEKDAY_NAMES.indexOf(m[2])));
  }

  function parseDates(text, anchor) {
    const dates = [];
    const push = (y, m, d) => {
      const date = makeDate(y, m, d);
      if (date && isPlannerDate(date) && !dates.includes(date)) dates.push(date);
    };

    if (RX.invalidIsoHint.test(text)) {
      for (const m of allMatches(RX.isoDate, text)) push(Number(m.groups.y), Number(m.groups.m), Number(m.groups.d));
      return dates;
    }
    for (const m of allMatches(RX.enDateMd, text)) {
      const month = monthNumber(m.groups.mon);
      push(m.groups.y ? Number(m.groups.y) : inferYear(month, anchor), month, Number(m.groups.d));
    }
    if (dates.length) return dates;

    const slashIsFinal = RX.invalidSlashHint.test(text);
    for (const m of allMatches(RX.slashDate, text)) {
      const afterDay = text.slice(m.index + m[0].length - m.groups.tail.length);
      if (RX.fractionUnit.test(afterDay)) continue;
      const month = Number(m.groups.m);
      push(inferYear(month, anchor), month, Number(m.groups.d));
    }
    if (slashIsFinal || dates.length) return dates;

    for (const m of allMatches(RX.monthPart, text)) {
      const month = monthNumber(m.groups.mon);
      const year = inferYear(month, anchor);
      const part = m.groups.part.toLowerCase();
      const day = /^(early|start)/.test(part) ? 1 : part.startsWith("mid") ? 15 : daysInMonth(year, month);
      const date = makeDate(year, month, day);
      if (date && isPlannerDate(date)) dates.push(date);
    }
    if (dates.length) return dates;

    const lower = text.toLowerCase();
    const plain = lower.replaceAll("\u2019", "'");
    const explicit = plain.match(RX.plannerYear);
    for (const [name, month, day] of HOLIDAY_ALIASES) {
      if (!plain.includes(name)) continue;
      const date = makeDate(explicit ? Number(explicit[1]) : inferYear(month, anchor), month, day);
      if (isPlannerDate(date)) return [date];
    }

    if (lower.includes("day after tomorrow")) return [clampDate(addDays(anchor, 2))];
    if (lower.includes("tomorrow")) return [clampDate(addDays(anchor, 1))];
    if (lower.includes("yesterday")) return [clampDate(addDays(anchor, -1))];
    if (lower.includes("end of this month")) {
      const [y, m] = [yearOf(anchor), monthOf(anchor)];
      return [makeDate(y, m, daysInMonth(y, m))];
    }
    const weekday = parseRelativeWeekday(lower, anchor);
    if (weekday) return [weekday];
    if (lower.includes("today") || lower.includes("selected date")) return [anchor];
    return [];
  }

  const parseDate = (text, anchor) => parseDates(text, anchor)[0] || null;

  function detectRecurrence(lower) {
    let repeat = "None";
    if (RX.everyTwoWeeks.test(lower)) repeat = "Biweekly";
    else if (hasWord(lower, ["weekly", "every week"]) || RX.everyWeekday.test(lower)) repeat = "Weekly";
    else if (hasWord(lower, ["monthly", "every month"])) repeat = "Monthly";
    if (repeat === "None") return { repeat, count: null };
    // Drop "every 2 weeks" first so its number is not read as the number of occurrences.
    const rest = lower.replace(new RegExp(RX.everyTwoWeeks.source, "g"), " ");
    const m = rest.match(RX.repeatCount);
    return { repeat, count: m ? Number(m.groups.n) : null };
  }

  function findProject(lower, projects) {
    const byCode = projects.find((p) => {
      const code = p.code.toLowerCase();
      return chars(code).length >= 2 && hasToken(lower, code);
    });
    if (byCode) return byCode;
    const byName = projects.find((p) => p.name && lower.includes(p.name.toLowerCase()));
    if (byName) return byName;

    const saysProject = lower.includes("project");
    let best = null;
    let bestHits = 0;
    for (const p of projects) {
      const hits = splitSpaces(p.name.toLowerCase()).filter(
        (t) => chars(t).length >= 2 && !PROJECT_NAME_STOPWORDS.includes(t) && hasToken(lower, t)
      ).length;
      if ((hits >= 2 || (hits === 1 && saysProject)) && hits > bestHits) {
        best = p;
        bestHits = hits;
      }
    }
    return best;
  }

  function detectPriority(lower) {
    if (RX.highPriority.test(lower)) return "High";
    if (RX.lowPriority.test(lower)) return "Low";
    if (RX.mediumPriority.test(lower)) return "Medium";
    return hasStem(lower, ["milestone", "deploy", "release", "launch"]) ? "High" : "Medium";
  }

  const detectCategory = (lower) => (CATEGORIES.find(([, stems]) => hasStem(lower, stems)) || ["Dev"])[0];
  const detectColor = (lower) => (COLORS.find(([, names]) => hasWord(lower, names)) || ["#38bdf8"])[0];

  function extractQuarter(lower) {
    const words = [["q1", 1], ["q2", 2], ["q3", 3], ["q4", 4], ["annual", 0]];
    const hit = words.find(([w]) => hasWord(lower, [w]));
    return hit ? hit[1] : null;
  }

  function extractQuoted(raw) {
    const m = raw.match(RX.quoted);
    return m ? (m[1] ?? m[2] ?? m[3]).trim() : "";
  }

  /** Collapses whitespace and drops dangling connector words left by the strip rules. */
  function tidyTitle(text) {
    const trimEdges = (s) => s.replace(/^[,.:;\-/~]+|[,.:;\-/~]+$/g, "");
    const edgeWords = ["on", "for", "to", "in", "at", "from", "starting", "by", "of", "until", "through", "called", "named", "titled"];
    const isEdge = (t) => {
      const bare = trimEdges(t);
      return bare === "" || edgeWords.includes(bare.toLowerCase());
    };
    const tokens = splitSpaces(text);
    while (tokens.length && isEdge(tokens[0])) tokens.shift();
    while (tokens.length && isEdge(tokens[tokens.length - 1])) tokens.pop();
    return trimEdges(tokens.join(" ")).trim();
  }

  function removeToken(text, token) {
    if (!token) return text;
    const escaped = token.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    if (!/^[\x00-\x7f]*$/.test(token)) return text.replaceAll(token, " ");
    const bounded = /^[a-z0-9]+$/i.test(token);
    return text.replace(
      new RegExp(bounded ? `(?<![a-z0-9])${escaped}(?![a-z0-9])` : escaped, "gi"),
      " "
    );
  }

  const stripAll = (text, patterns) => patterns.reduce((s, re) => s.replace(re, " "), text);
  const limitChars = (text, max) => chars(text).slice(0, max).join("");

  /** Removes the command, date, project and priority words around a task title. */
  function stripPlanWords(raw, project) {
    let s = raw;
    if (project) {
      for (const token of [`[${project.code}]`, project.code, project.name]) s = removeToken(s, token);
    }
    return tidyTitle(stripAll(s, STRIP_PLAN));
  }

  function cleanPlanTitle(raw, project) {
    // 'Add "Team dinner" on May 2' quotes the title; 'Fix the "broken" build' only quotes a word.
    const quoted = extractQuoted(raw);
    if (quoted && !stripPlanWords(raw.slice(0, raw.match(RX.quoted).index), project)) {
      return limitChars(quoted, MAX_TITLE_CHARS);
    }
    return limitChars(stripPlanWords(raw, project), MAX_TITLE_CHARS) || DEFAULT_TASK_TITLE;
  }

  /** Adds "(2/4)" to recurring titles while keeping them inside the title limit. */
  function numberedTitle(title, index, total) {
    if (total <= 1) return title;
    const suffix = ` (${index + 1}/${total})`;
    return limitChars(title, MAX_TITLE_CHARS - suffix.length).trimEnd() + suffix;
  }

  /* ==================== AGENT: CARDS ==================== */

  function card(fields) {
    return {
      kind: "summary",
      title: "",
      subtitle: null,
      badge: null,
      color: null,
      date: null,
      project_id: null,
      progress: null,
      prompt_action: null,
      ...fields,
    };
  }

  const projectCard = (p) =>
    card({
      kind: "project",
      title: `[${p.code}] ${p.name}`,
      subtitle: `Tasks ${p.done_count}/${p.total_plans} done · ★ Milestones ${p.done_milestone_count}/${p.milestone_count}`,
      badge: `${p.completion_rate}%`,
      color: p.color,
      date: p.target_date,
      project_id: p.id,
      progress: p.completion_rate,
    });

  function planCard(plan, projects) {
    const proj = projects.find((p) => p.id === plan.project_id);
    return card({
      kind: plan.is_milestone ? "milestone" : "plan",
      title: `${plan.is_milestone ? "★ " : ""}${plan.title}`,
      subtitle: `${plan.date} · ${proj ? `[${proj.code}]` : "General"} · ${statusLabel(plan.status)}`,
      badge: plan.is_milestone ? "Milestone" : plan.category,
      color: proj ? proj.color : "#38bdf8",
      date: plan.date,
      project_id: plan.project_id,
    });
  }

  const view = (name) => ({ type: "SwitchView", view: name });
  const focusProject = (id) => ({ type: "FocusProject", project_id: id });
  const focusDate = (date, projectId = null) => ({
    type: "FocusDate", year: yearOf(date), month: monthOf(date), date, project_id: projectId,
  });
  const focusMonth = (year, month, projectId = null, milestoneOnly = null) => ({
    type: "FocusMonth", year, month, project_id: projectId, milestone_only: milestoneOnly,
  });

  const respond = (intent, reply, extra = {}) => ({
    reply, intent, engine: "local", mutated: false, cards: [], actions: [], suggestions: [], ...extra,
  });

  function helpResponse() {
    return respond(
      "help",
      "Hello! I'm **Blue Hat Agent**, your hack-mas 2026 & 2027 project/calendar assistant. I handle **single & recurring tasks, batch date shifts, keyword search, free weekday recommendations, and project briefings** in plain English.",
      {
        cards: [
          card({
            title: "Single · Recurring Tasks & Milestones",
            subtitle: "Automatic parsing of weekly/biweekly/monthly recurrence, dates, and projects",
            badge: "Calendar",
            color: "#38bdf8",
            prompt_action: "Add weekly standup 4 times for BSH starting Jan 5",
          }),
          card({
            title: "Batch Date Shift & Keyword Search",
            subtitle: "Shift a month or project's tasks transactionally, or search across plans",
            badge: "Batch",
            color: "#818cf8",
            prompt_action: "Search: Demo",
          }),
          card({
            title: "Free Weekday Finder & Project Briefing",
            subtitle: "Recommend open weekdays avoiding 2027 holidays and existing tasks",
            badge: "Assist",
            color: "#34d399",
            prompt_action: "Recommend free weekdays in February",
          }),
        ],
        suggestions: [
          "Add milestone Deploy Check for BSH on March 18",
          "Add weekly standup 4 times for BSH starting Jan 5",
          "Push all March plans back 1 week",
          "Briefing on all projects",
        ],
      }
    );
  }

  /* ==================== AGENT: HANDLERS ==================== */

  function handleBatchShift(ctx) {
    const { lower, anchor, projects, plans, store } = ctx;
    const m = lower.match(RX.shiftAmount);
    const words = { a: 1, an: 1, one: 1, two: 2, three: 3, four: 4 };
    const num = words[m.groups.num] ?? Number(m.groups.num);
    if (num <= 0) {
      return respond(
        "batch_shift_invalid",
        "Shift amount must be at least 1 day or 1 week (e.g., `Push all March plans back 1 week`).",
        { suggestions: ["Push all March plans back 1 week", "Move all January plans 3 days earlier"] }
      );
    }
    const days = Math.min(365, m.groups.unit.startsWith("week") ? num * 7 : num);
    const delta = hasWord(lower, ["earlier", "forward", "sooner"]) ? -days : days;
    const target = resolveMonth(lower, anchor);
    const project = findProject(lower, projects);
    const includeDone = lower.includes("include done");

    // "Move MVP Internal Demo 3 days later" names one task, so only that task moves.
    const named = plans
      .filter((p) => hasToken(lower, p.title.toLowerCase()))
      .reduce((best, p) => (!best || chars(p.title).length >= chars(best.title).length ? p : best), null);
    const month = target || (project ? null : { year: yearOf(anchor), month: monthOf(anchor) });
    const matching = named
      ? [named]
      : plans.filter(
          (p) =>
            (!month || (yearOf(p.date) === month.year && monthOf(p.date) === month.month)) &&
            (!project || p.project_id === project.id) &&
            (includeDone || p.status !== "Done")
        );
    if (!matching.length) {
      return respond(
        "batch_shift_empty",
        "No matching pending plans found to shift. Try specifying a month or project code (e.g., `Push all March plans back 1 week`).",
        { suggestions: ["Push all January plans back 3 days", "Briefing on all projects"] }
      );
    }

    let moved = 0;
    let clamped = 0;
    const ids = new Set(matching.map((p) => p.id));
    const shifted = store.plans
      .filter((p) => ids.has(p.id))
      .sort((a, b) => a.date.localeCompare(b.date));
    for (const p of shifted) {
      const wanted = addDays(p.date, delta);
      const next = clampDate(wanted);
      if (next !== wanted) clamped++;
      if (next !== p.date) moved++;
      p.date = next;
    }
    const cards = shifted.slice(0, 5).map((p) => planCard(p, projects));
    if (!moved) {
      return respond(
        "batch_shift_boundary",
        "Target plans are already at the planner boundary (2026-12-01 ~ 2027-12-31) and cannot be shifted further.",
        { cards, suggestions: ["Briefing on all projects"] }
      );
    }
    const first = shifted[0].date;
    const direction = delta > 0 ? `pushed back by ${delta} day(s)` : `moved earlier by ${-delta} day(s)`;
    const note = clamped ? ` (${clamped} clamped at boundary)` : "";
    const shown = target || { year: yearOf(anchor), month: monthOf(anchor) };
    let scope = ` in ${monthLabel(shown.month)} ${shown.year}`;
    if (named) scope = "";
    else if (!target && project) scope = ` in [${project.code}]`;
    return respond("batch_shift_plans", `Shifted **${moved} task(s)**${scope} (${direction}) in a single transaction!${note}`, {
      mutated: true,
      cards,
      actions: [view("calendar"), focusMonth(yearOf(first), monthOf(first), project ? project.id : null, false)],
      suggestions: [`Show ${monthLabel(monthOf(first))} schedule`, "Open 2027 roadmap"],
    });
  }

  function handleSearch({ raw, projects, plans }) {
    const prefixed = raw.match(RX.searchPrefix);
    const keyword = (extractQuoted(raw) || (prefixed ? prefixed[1] : "")).trim();
    if (!keyword) {
      return respond("search_plans", "Please include a keyword to search (e.g., `Search: Demo`).", {
        suggestions: ["Search: Demo", "Search: hack-mas"],
      });
    }
    const needle = keyword.toLowerCase();
    const results = plans.filter(
      (p) => p.title.toLowerCase().includes(needle) || (p.note || "").toLowerCase().includes(needle)
    );
    return respond(
      "search_plans",
      results.length
        ? `Found **${results.length} result(s)** for **"${keyword}"** — click any card to jump to its date!`
        : `No matching plans found for **"${keyword}"**.`,
      {
        cards: results.slice(0, 6).map((p) => planCard(p, projects)),
        actions: results.length ? [view("calendar"), focusDate(results[0].date)] : [],
        suggestions: ["Show upcoming milestones", "Briefing on all projects"],
      }
    );
  }

  function handleCreatePlan({ raw, lower, anchor, projects, selectedProjectId, store }) {
    const parsed = parseDate(raw, anchor);
    if (!parsed) {
      const suggestions = [
        "Add milestone Final Review for BSH on March 15",
        "Add weekly standup 4 times for BSH starting Jan 5",
      ];
      const dateText = raw.match(RX.dateLike);
      if (dateText) {
        return respond(
          "invalid_date",
          `**${dateText[0]}** isn't a date in this planner. Please use a real date between Dec 1, 2026 and Dec 31, 2027.`,
          { suggestions }
        );
      }
      if (cleanPlanTitle(raw, null) === DEFAULT_TASK_TITLE) {
        return respond(
          "create_plan_help",
          "What should I add? Include a title, and a date if you have one.",
          { suggestions }
        );
      }
    }
    const start = parsed || anchor;
    const { repeat, count } = detectRecurrence(lower);
    const dates = expandDates(start, repeat, count);

    let project = null;
    if (!containsAny(lower, ["general task", "no project", "personal only"])) {
      project = findProject(lower, projects);
      if (!project && containsAny(lower, ["current project", "this project"])) {
        project = projects.find((p) => p.id === selectedProjectId) || null;
      }
    }

    const isMilestone =
      lower.includes("★") || hasStem(lower, ["milestone", "launch", "release", "kickoff", "submission"]);
    const status = lower.includes("as done") ? "Done" : lower.includes("in progress") ? "InProgress" : "Planned";
    const category = detectCategory(lower);
    const title = cleanPlanTitle(raw, project);
    const items = dates.map((date, i) => ({
      id: uid(),
      date,
      title: numberedTitle(title, i, dates.length),
      category,
      status,
      priority: detectPriority(lower),
      is_milestone: isMilestone,
      project_id: project ? project.id : null,
      note: `Created via Blue Hat Agent ("${raw}")`,
      created_at: nowIso(),
    }));
    store.plans.push(...items);

    const label = project ? `[${project.code}] ${project.name}` : "General";
    const recurring = items.length > 1;
    const month = monthLabel(monthOf(start));
    return respond(
      recurring ? "create_recurring_plans" : "create_plan",
      recurring
        ? `Scheduled **${items.length}** recurring tasks (**${title}**) starting ${start} and jumped to the calendar! (Project: ${label})`
        : `Added **${title}**${isMilestone ? " ★ Milestone" : ""} on ${start} and focused the calendar! (Project: ${label} · Category: ${category})`,
      {
        mutated: true,
        cards: items.slice(0, 4).map((p) => planCard(p, projects)),
        actions: [view("calendar"), focusDate(start)],
        suggestions: [`Show ${month} schedule`, `Mark ${title} as done`, `Recommend free weekdays in ${month}`],
      }
    );
  }

  function parseMonthRange(raw) {
    const m = raw.match(RX.monthRange);
    if (!m) return null;
    const [a, b] = [monthNumber(m.groups.m1), monthNumber(m.groups.m2)].sort((x, y) => x - y);
    return [makeDate(TARGET_YEAR, a, 1), makeDate(TARGET_YEAR, b, daysInMonth(TARGET_YEAR, b))];
  }

  function projectDates(raw, lower) {
    const dates = parseDates(raw, "2027-01-01").sort();
    if (dates.length >= 2) return [dates[0], dates[dates.length - 1]];
    const range = parseMonthRange(raw);
    if (range) return range;
    const quarter = extractQuarter(lower);
    if (quarter !== null) return QUARTERS[quarter];
    if (hasWord(lower, ["h1", "first half"])) return ["2027-01-01", "2027-06-30"];
    if (hasWord(lower, ["h2", "second half"])) return ["2027-07-01", "2027-12-31"];
    if (dates.length === 1) return [dates[0], clampDate(addDays(dates[0], 60))];
    return ["2027-01-01", "2027-06-30"];
  }

  function handleCreateProject({ raw, lower, store }) {
    const explicitCode = raw.match(RX.codeExplicit);
    const [start, target] = projectDates(raw, lower);
    let name = extractQuoted(raw) || tidyTitle(stripAll(raw, STRIP_PROJECT));
    if (!/[\p{L}\p{N}]/u.test(name)) name = "New 2027 Project";
    name = limitChars(name, MAX_PROJECT_NAME_CHARS);
    const initials = name.replace(/[^a-z0-9]/gi, "").slice(0, 4).toUpperCase();
    const project = {
      id: uid(),
      name,
      code: explicitCode ? explicitCode[1].toUpperCase() : initials.length >= 2 ? initials : "PROJ",
      color: detectColor(lower),
      status: RX.planningStatus.test(lower)
        ? "Planning"
        : containsAny(lower, ["onhold", "on hold"]) ? "OnHold" : "Active",
      start_date: start,
      target_date: target,
      description: `Created via Blue Hat Agent ("${raw}")`,
      created_at: nowIso(),
    };
    store.projects.push(project);
    return respond(
      "create_project",
      `Created new project **[${project.code}] ${name}** (${start} ~ ${target}) and selected it in the Project Hub!`,
      {
        mutated: true,
        cards: [projectCard(buildProjectOverview(store, project))],
        actions: [view("projects"), focusProject(project.id)],
        suggestions: [
          `Add kickoff milestone for ${project.code} on ${monthLabel(monthOf(start))} ${dayOf(start)}`,
          "Open 2027 roadmap",
          "Briefing on all projects",
        ],
      }
    );
  }

  function findGoal(lower, quarter, project, goals) {
    let best = null;
    let bestScore = 0;
    for (const g of goals) {
      if (quarter !== null && g.quarter !== quarter) continue;
      let score = quarter !== null ? 10 : 0;
      if (project && g.project_id === project.id) score += 50;
      for (const t of splitSpaces(g.title.toLowerCase())) {
        const size = chars(t).length;
        if (size >= 2 && !GOAL_MATCH_STOPWORDS.includes(t) && hasToken(lower, t)) score += size * 5;
      }
      if (score > bestScore) {
        best = g;
        bestScore = score;
      }
    }
    return best;
  }

  function handleGoal({ raw, lower, projects, goals, selectedProjectId, store }) {
    const pctMatch = raw.match(RX.percent);
    const pct = pctMatch ? Math.min(100, Number(pctMatch[1])) : null;
    const isCreate =
      !RX.leadingChange.test(lower) && (RX.leadingCreate.test(lower) || hasWord(lower, ["add", "create"]));
    const isDelete = !isCreate && hasWord(lower, ["delete", "remove"]);
    const quarter = extractQuarter(lower);
    const project = findProject(lower, projects);
    const roadmap = { actions: [view("roadmap")] };

    if (!isCreate) {
      if (!isDelete && pct === null) {
        return respond(
          "goal_update_help",
          "Please specify a percentage (%) to update goal progress (e.g., `Set Q1 goal progress to 80%`).",
          { ...roadmap, suggestions: ["Set Q1 goal progress to 80%", "Add Q2 goal: Ship Core Architecture"] }
        );
      }
      const goal = findGoal(lower, quarter, project, goals);
      if (!goal) {
        return respond(
          "goal_not_found",
          isDelete
            ? "Could not find a matching goal to delete. Try including a quarter (e.g., `Q1`) or keywords from the goal title."
            : "Could not find a matching goal to update. Please check the quarter (`Q1`–`Q4`) or title keywords.",
          { suggestions: ["Open 2027 roadmap"] }
        );
      }
      if (isDelete) {
        store.goals = store.goals.filter((g) => g.id !== goal.id);
        return respond("delete_goal", `Deleted ${quarterLabel(goal.quarter)} goal **${goal.title}**.`, {
          ...roadmap,
          mutated: true,
          suggestions: ["Open 2027 roadmap"],
        });
      }
      goal.progress = pct;
      return respond("update_goal", `Updated **${goal.title}** progress to **${pct}%**!`, {
        ...roadmap,
        mutated: true,
        cards: [
          card({
            kind: "goal",
            title: goal.title,
            subtitle: `Progress updated to ${pct}%`,
            badge: quarterLabel(goal.quarter),
            color: "#38bdf8",
            project_id: goal.project_id,
            progress: pct,
          }),
        ],
        suggestions: ["Briefing on all projects", "Open 2027 roadmap"],
      });
    }

    const goal = {
      id: uid(),
      quarter: quarter ?? 1,
      title:
        extractQuoted(raw) ||
        limitChars(tidyTitle(stripAll(raw, STRIP_GOAL)), MAX_TITLE_CHARS) ||
        "New Quarterly Goal",
      progress: pct ?? 0,
      project_id: project ? project.id : lower.includes("current project") ? selectedProjectId || null : null,
      note: "Created via Blue Hat Agent",
      created_at: nowIso(),
    };
    store.goals.push(goal);
    const label = quarterLabel(goal.quarter);
    return respond(
      "create_goal",
      `Added ${label} goal **${goal.title}** (${goal.progress}%) and opened the Roadmap & Goals view!`,
      {
        ...roadmap,
        mutated: true,
        cards: [
          card({
            kind: "goal",
            title: goal.title,
            subtitle: `Initial progress ${goal.progress}%`,
            badge: label,
            color: "#38bdf8",
            project_id: goal.project_id,
            progress: goal.progress,
          }),
        ],
        suggestions: [`Set ${label} goal progress to 50%`, "Briefing on all projects"],
      }
    );
  }

  /** Projects are never deleted from chat; without this "Delete project X" could remove a task. */
  function guardProjectDelete({ lower, projects, plans }) {
    const namesTask =
      hasStem(lower, ["task", "plan", "milestone"]) || plans.some((p) => hasToken(lower, p.title.toLowerCase()));
    if (namesTask || !hasWord(lower, ["project"]) || !hasWord(lower, ["delete", "remove", "cancel"])) return null;
    const target = findProject(lower, projects);
    return respond(
      "project_delete_help",
      "Projects can't be deleted from chat. Open the project in the Project Hub, choose **Edit**, then **Delete** — its tasks are kept as General tasks.",
      {
        cards: target ? [projectCard(target)] : [],
        actions: target ? [view("projects"), focusProject(target.id)] : [view("projects")],
        suggestions: ["Briefing on all projects"],
      }
    );
  }

  /** Picks the task a prompt refers to: a full title match first, then the share of matching words. */
  function findTargetPlan({ raw, lower, anchor, plans, projects }) {
    const hasDate = RX.enDateMd.test(raw) || RX.isoDate.test(raw);
    const wanted = hasDate ? parseDate(raw, anchor) : null;
    const rest = [RX.enDateMd, RX.isoDate].reduce(
      (s, re) => s.replace(new RegExp(re.source, `${re.flags}g`), " "),
      lower
    );
    const project = findProject(lower, projects);
    const code = project ? project.code.toLowerCase() : null;
    const isNumber = (t) => /^[0-9]+$/.test(t);
    const query = splitWords(rest).filter(
      (t) => (isNumber(t) || (chars(t).length >= 2 && !PLAN_MATCH_STOPWORDS.includes(t))) && t !== code
    );

    let best = null;
    let bestScore = -1;
    for (const plan of plans) {
      const title = plan.title.toLowerCase();
      const fullTitle = hasToken(lower, title);
      const words = new Set(splitWords(title));
      const hits = query.filter((q) => words.has(q));
      const dateOk = !wanted || plan.date === wanted;
      // "Article 2" must never pick "Article 1", so every number in the prompt has to match.
      const numbersOk = query.every((q) => !isNumber(q) || words.has(q));
      if (!fullTitle && (!dateOk || !numbersOk || !hits.length || hits.length * 2 < query.length)) continue;
      let score = hits.reduce((sum, h) => sum + chars(h).length, 0);
      if (fullTitle) score += 1000 + chars(title).length;
      if (wanted && dateOk) score += 500;
      if (project && plan.project_id === project.id) score += 3;
      if (score > bestScore) {
        best = plan;
        bestScore = score;
      }
    }
    return best;
  }

  function handlePlanStatusOrDelete(ctx) {
    const { raw, lower, plans, projects, store } = ctx;
    const lead = lower.match(RX.leadingChange);
    const isDelete = hasWord(lead ? lead[0] : lower, ["delete", "remove", "cancel"]);
    const status = lower.includes("in progress") ? "InProgress" : hasWord(lower, ["planned"]) ? "Planned" : "Done";
    const plan = findTargetPlan(ctx);

    if (!plan) {
      const open = plans.filter((p) => p.status !== "Done").slice(0, 3);
      return respond(
        "plan_not_found",
        `Could not find a task matching "${raw}". Try including key words from the task title (e.g., \`Mark MVP Internal Demo as done\`).`,
        { cards: open.map((p) => planCard(p, projects)), suggestions: open.map((p) => `Mark ${p.title} as done`) }
      );
    }
    const month = monthLabel(monthOf(plan.date));
    if (isDelete) {
      store.plans = store.plans.filter((p) => p.id !== plan.id);
      return respond("delete_plan", `Deleted **${plan.title}** (${plan.date}).`, {
        mutated: true,
        actions: [focusMonth(yearOf(plan.date), monthOf(plan.date))],
        suggestions: [`Show ${month} schedule`],
      });
    }
    plan.status = status;
    return respond(
      "update_plan_status",
      `Updated **${plan.title}** (${plan.date}) to **${statusLabel(status)}**! Linked project progress has been recalculated.`,
      {
        mutated: true,
        cards: [planCard(plan, projects)],
        actions: plan.project_id ? [view("projects"), focusProject(plan.project_id)] : [focusDate(plan.date)],
        suggestions: ["Briefing on all projects", `Show ${month} schedule`],
      }
    );
  }

  function handleFreeSlots({ lower, anchor, plans }) {
    const { year, month } = resolveMonth(lower, anchor) || { year: yearOf(anchor), month: monthOf(anchor) };
    const taken = new Set([
      ...holidaysForYearMonth(year, month).map((h) => h.date),
      ...plans.map((p) => p.date),
    ]);
    const free = [];
    for (let day = 1; day <= daysInMonth(year, month); day++) {
      const date = makeDate(year, month, day);
      if (mondayIndex(date) < 5 && !taken.has(date)) free.push(date);
    }
    const picked =
      free.length <= 4 ? free : [0, 1, 2, 3].map((i) => free[Math.floor((i * (free.length - 1)) / 3)]);
    const label = monthLabel(month);
    return respond(
      "free_slots",
      `Found **${free.length} open weekdays** in ${label} ${year} (excluding weekends, holidays, and existing tasks). Here are ${picked.length} balanced recommendations — click a card to schedule immediately!`,
      {
        cards: picked.map((d) =>
          card({
            kind: "free_slot",
            title: `${label} ${dayOf(d)} (${WEEKDAYS[weekdayOf(d)]})`,
            subtitle: "Open weekday — no holidays, weekends, or existing tasks",
            badge: "Open Slot",
            color: "#34d399",
            date: d,
            prompt_action: `Add focus sprint for BSH on ${d}`,
          })
        ),
        actions: [view("calendar"), focusMonth(year, month, null, false)],
        suggestions: [...picked.slice(0, 2).map((d) => `Add milestone on ${d}`), `Show ${label} holidays`],
      }
    );
  }

  function handleHolidays({ lower, anchor }) {
    const scope = containsAny(lower, ["all holidays", "2027 holidays", "full year"])
      ? null
      : resolveMonth(lower, anchor);
    const holidays = scope ? holidaysForYearMonth(scope.year, scope.month) : holidays2027();
    const year = holidays.length ? yearOf(holidays[0].date) : scope.year;
    const month = scope ? scope.month : monthOf(holidays[0].date);
    const label = monthLabel(month);
    let reply = `There are **${holidays.length} public holidays** in 2027 (including substitute holidays), anchored around Lunar New Year (Feb 6–9) and Chuseok (Sep 14–16).`;
    if (scope) {
      reply = holidays.length
        ? `There are **${holidays.length} holiday(s)** in ${label} ${scope.year}. Focused the calendar on ${label}!`
        : `There are no public holidays in ${label} ${scope.year} — great month for focused project sprints!`;
    }
    return respond("holidays", reply, {
      cards: holidays.slice(0, 8).map((h) =>
        card({
          kind: "holiday",
          title: `${h.date.slice(5).replace("-", "/")} · ${h.name}`,
          subtitle: `${h.date} (${WEEKDAYS[weekdayOf(h.date)]})${h.is_substitute ? " · Substitute Holiday" : ""}`,
          badge: "Holiday",
          color: "#fb7185",
          date: h.date,
        })
      ),
      actions: [view("calendar"), focusMonth(year, month, null, false)],
      suggestions: ["Show February calendar", "Show September holidays", `Recommend free weekdays in ${label}`],
    });
  }

  function handleBriefing({ lower, projects, plans, goals, selectedProjectId }) {
    let project = findProject(lower, projects);
    if (!project && containsAny(lower, ["this project", "current project"])) {
      project = projects.find((p) => p.id === selectedProjectId) || null;
    }
    if (project) {
      const next = project.next_milestone;
      const open = plans.filter((p) => p.project_id === project.id && p.status !== "Done").slice(0, 3);
      return respond(
        "project_briefing",
        `**[${project.code}] ${project.name}** Briefing: ${project.done_count}/${project.total_plans} tasks completed (**${project.completion_rate}%**), milestones ${project.done_milestone_count}/${project.milestone_count}. ${next ? `Next key milestone: **${next.title} (${next.date})**.` : "All milestones completed!"}`,
        {
          cards: [projectCard(project), ...open.map((p) => planCard(p, projects))],
          actions: [view("projects"), focusProject(project.id)],
          suggestions: [
            `Push ${project.code} plans back 3 days`,
            `Add milestone Check-in for ${project.code} on March 20`,
            "Briefing on all projects",
          ],
        }
      );
    }

    if (lower.includes("milestone")) {
      const upcoming = plans.filter((p) => p.is_milestone && p.status !== "Done").slice(0, 5);
      const first = upcoming.length ? upcoming[0].date : "2027-01-01";
      return respond(
        "upcoming_milestones",
        `You have **${upcoming.length} upcoming key milestone(s)** sorted chronologically!`,
        {
          cards: upcoming.map((p) => planCard(p, projects)),
          actions: [view("calendar"), focusMonth(yearOf(first), monthOf(first), null, true)],
          suggestions: ["Open 2027 roadmap", "Briefing on all projects"],
        }
      );
    }

    const average = goals.length
      ? Math.floor(goals.reduce((sum, g) => sum + g.progress, 0) / goals.length)
      : 0;
    const done = plans.filter((p) => p.status === "Done").length;
    return respond(
      "overall_briefing",
      `**Blue Santa hat Overview (hack-mas 2026 -> 2027)**: ${projects.length} projects, ${done}/${plans.length} tasks completed, and **${average}%** average goal progress. Click any card below to inspect its Kanban workspace!`,
      {
        cards: projects.map(projectCard),
        actions: [view("projects")],
        suggestions: ["Show upcoming milestones", "Open 2027 roadmap", "Recommend free weekdays in February"],
      }
    );
  }

  function handleCalendar({ raw, lower, anchor, projects, plans }) {
    if (lower.includes("roadmap") || (lower.includes("goal") && !extractMonth(lower))) {
      return respond("open_roadmap", "Opened the **2026–2027 Annual Roadmap & Quarterly Goals** view!", {
        cards: projects.map(projectCard),
        actions: [view("roadmap")],
        suggestions: ["Set Q1 goal progress to 80%", "Show January schedule"],
      });
    }
    const project = findProject(lower, projects);
    const projectId = project ? project.id : null;
    const inScope = (p) => !project || p.project_id === project.id;
    const milestoneOnly = lower.includes("milestone");

    const date = parseDate(raw, anchor);
    if (date) {
      const dayPlans = plans.filter((p) => p.date === date && inScope(p));
      return respond("query_date", `Focused calendar on **${date}** — **${dayPlans.length} task(s)** scheduled.`, {
        cards: dayPlans.map((p) => planCard(p, projects)),
        actions: [view("calendar"), focusDate(date, projectId)],
        suggestions: [`Add task on ${date}`, `Show ${monthLabel(monthOf(date))} schedule`],
      });
    }

    const { year, month } =
      resolveMonth(lower, anchor) ||
      (lower.includes("hack-mas")
        ? { year: HACKMAS_YEAR, month: 12 }
        : { year: yearOf(anchor), month: monthOf(anchor) });
    const label = monthLabel(month);
    const monthPlans = plans.filter(
      (p) =>
        yearOf(p.date) === year && monthOf(p.date) === month && inScope(p) && (!milestoneOnly || p.is_milestone)
    );
    return respond(
      "query_month",
      `Focused calendar on **${label} ${year}**${project ? ` [${project.code}]` : ""}${milestoneOnly ? " (Milestones only)" : ""} — **${monthPlans.length} task(s)** scheduled.`,
      {
        cards: monthPlans.slice(0, 5).map((p) => planCard(p, projects)),
        actions: [view("calendar"), focusMonth(year, month, projectId, milestoneOnly)],
        suggestions: [
          `Recommend free weekdays in ${label}`,
          `Push all ${label} plans back 1 week`,
          `Show ${label} holidays`,
        ],
      }
    );
  }

  function runAgent(store, body) {
    const raw = String(body.prompt || "").trim();
    if (!raw) return helpResponse();
    const lower = raw.toLowerCase();
    const month = Math.max(1, Math.min(12, Number(body.calendar_month) || 1));
    const ctx = {
      raw,
      lower,
      store,
      anchor: isPlannerDate(body.selected_date) ? body.selected_date : makeDate(TARGET_YEAR, month, 1),
      projects: listOverviews(store),
      plans: sortPlans(store.plans),
      goals: sortGoals(store.goals),
      selectedProjectId: body.selected_project_id || null,
    };

    if (isHelpPrompt(lower)) return helpResponse();
    // A leading "mark / complete / delete …" verb always decides the intent.
    if (RX.leadingChange.test(lower)) {
      if (isGoalMutationPrompt(lower)) return handleGoal(ctx);
      return guardProjectDelete(ctx) || handlePlanStatusOrDelete(ctx);
    }
    if (isBatchShiftPrompt(lower)) return handleBatchShift(ctx);
    if (isSearchPrompt(lower)) return handleSearch(ctx);
    if (isCreateProjectPrompt(lower, raw)) return handleCreateProject(ctx);
    if (isGoalMutationPrompt(lower)) return handleGoal(ctx);
    if (isPlanStatusOrDeletePrompt(lower)) return handlePlanStatusOrDelete(ctx);
    if (isFreeSlotPrompt(lower)) return handleFreeSlots(ctx);
    if (isHolidayPrompt(lower)) return handleHolidays(ctx);
    if (isCreatePlanPrompt(raw, lower)) return handleCreatePlan(ctx);
    if (isBriefingPrompt(lower, ctx.projects)) return handleBriefing(ctx);
    if (isCalendarPrompt(raw, lower)) return handleCalendar(ctx);

    const s = computeSummary(store);
    return respond(
      "fallback",
      `Blue Hat Agent ready! You currently have ${s.active_projects} active projects, ${s.total_plans} total tasks (${s.done_count} completed), and ${s.total_milestones} key milestones. Try natural language commands for adding events, recurring plans, batch shifting, keyword search, or free weekday suggestions.`,
      {
        cards: ctx.projects.slice(0, 3).map(projectCard),
        suggestions: [
          "Add weekly standup 4 times for BSH starting Jan 5",
          "Push all March plans back 1 week",
          "Search: Demo",
          "Briefing on all projects",
        ],
      }
    );
  }

  function assist(store, body) {
    const prompt = String(body.prompt || "").trim();
    if (chars(prompt).length > 1000) throw new Error("Prompt must be 1,000 characters or fewer.");
    const res = runAgent(store, body);
    if (prompt) {
      const created_at = nowIso();
      store.agent_messages.push(
        { id: uid(), role: "user", content: prompt, intent: null, cards_json: null, created_at },
        {
          id: uid(),
          role: "assistant",
          content: res.reply,
          intent: res.intent,
          cards_json: res.cards.length ? JSON.stringify(res.cards) : null,
          created_at,
        }
      );
      store.agent_messages = store.agent_messages.slice(-500);
    }
    saveStore(store);
    return res;
  }

  /* ==================== EXPORT & IMPORT ==================== */

  function escapeIcs(text) {
    return text
      .replace(/\r\n?/g, "\n")
      .replace(/\\/g, "\\\\")
      .replace(/;/g, "\\;")
      .replace(/,/g, "\\,")
      .replace(/\n/g, "\\n")
      // eslint-disable-next-line no-control-regex
      .replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "");
  }

  /** RFC 5545 line folding: at most 75 UTF-8 octets per line, never splitting a character. */
  function foldIcs(line) {
    const size = (ch) => new Blob([ch]).size;
    let out = "";
    let used = 0;
    for (const ch of line) {
      const n = ch.charCodeAt(0) < 0x80 ? 1 : size(ch);
      if (used + n > 75) {
        out += "\r\n ";
        used = 1;
      }
      out += ch;
      used += n;
    }
    return `${out}\r\n`;
  }

  function buildIcs(store, params) {
    const projectId = params.get("project_id");
    const milestoneOnly = params.get("milestone_only") === "true";
    const holidayParam = params.get("include_holidays");
    const includeHolidays = holidayParam === null ? !projectId && !milestoneOnly : holidayParam === "true";
    const stamp = `${nowIso().slice(0, 19).replace(/[-:]/g, "")}Z`;
    const compact = (d) => d.replaceAll("-", "");
    const lines = [
      "BEGIN:VCALENDAR",
      "VERSION:2.0",
      "PRODID:-//Blue Santa hat//hack-mas 2026 & 2027 Project Planner//EN",
      "CALSCALE:GREGORIAN",
      "METHOD:PUBLISH",
      "X-WR-CALNAME:Blue Santa hat (hack-mas 2026-2027)",
      "X-WR-TIMEZONE:Asia/Seoul",
    ];
    const plans = sortPlans(store.plans).filter(
      (p) => (!projectId || p.project_id === projectId) && (!milestoneOnly || p.is_milestone)
    );
    for (const p of plans) {
      const project = store.projects.find((x) => x.id === p.project_id);
      const details = [`Category: ${p.category}`, `Priority: ${p.priority}`, `Status: ${statusLabel(p.status)}`];
      if (project) details.push(`Project: ${project.name} (${project.code})`);
      if (p.note) details.push(`Note: ${p.note}`);
      lines.push(
        "BEGIN:VEVENT",
        `UID:${p.id}@blue-santa-hat.local`,
        `DTSTAMP:${stamp}`,
        `DTSTART;VALUE=DATE:${compact(p.date)}`,
        `DTEND;VALUE=DATE:${compact(addDays(p.date, 1))}`,
        `SUMMARY:${escapeIcs(`${p.is_milestone ? "★ " : ""}${project ? `[${project.code}] ` : ""}${p.title}`)}`,
        `DESCRIPTION:${escapeIcs(details.join("\n"))}`,
        "STATUS:CONFIRMED",
        `CATEGORIES:${escapeIcs(p.category)}`,
        "END:VEVENT"
      );
    }
    for (const h of includeHolidays ? holidays2027() : []) {
      lines.push(
        "BEGIN:VEVENT",
        `UID:kr-holiday-${compact(h.date)}@blue-santa-hat.local`,
        `DTSTAMP:${stamp}`,
        `DTSTART;VALUE=DATE:${compact(h.date)}`,
        `DTEND;VALUE=DATE:${compact(addDays(h.date, 1))}`,
        `SUMMARY:${escapeIcs(`KR ${h.name}`)}`,
        "CATEGORIES:Holiday",
        "TRANSP:TRANSPARENT",
        "END:VEVENT"
      );
    }
    lines.push("END:VCALENDAR");
    return lines.map(foldIcs).join("");
  }

  function buildBackup(store) {
    return {
      version: APP_VERSION,
      exported_at: nowIso(),
      projects: store.projects.map(publicProject),
      plans: sortPlans(store.plans).map(publicPlan),
      goals: sortGoals(store.goals).map(publicGoal),
      agent_messages: store.agent_messages,
    };
  }

  const PLAN_STATUSES = ["Planned", "InProgress", "Done"];
  const PRIORITIES = ["High", "Medium", "Low"];
  const REPEATS = ["None", "Weekly", "Biweekly", "Monthly"];

  function check(ok, message) {
    if (!ok) throw new Error(message);
  }

  const isText = (value, max) =>
    typeof value === "string" && value.trim() !== "" && chars(value.trim()).length <= max;
  const isNote = (value) => value == null || (typeof value === "string" && chars(value.trim()).length <= 4000);
  const cleanNote = (value) => (typeof value === "string" && value.trim() ? value.trim() : null);
  const isColor = (value) => typeof value === "string" && /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(value.trim());

  function importBackup(store, body, replace) {
    const list = (key) => (Array.isArray(body?.[key]) ? body[key] : []);
    check(
      body && ["projects", "plans", "goals"].every((k) => Array.isArray(body[k])),
      "This file is not a Blue Santa hat backup."
    );
    const [projects, plans, goals, messages] = ["projects", "plans", "goals", "agent_messages"].map(list);
    check(
      [projects, plans, goals, messages].every((l) => l.length <= 10000),
      "Backup file exceeds maximum allowed item count (10,000)."
    );
    const known = new Set([...(replace ? [] : store.projects), ...projects].map((p) => p.id));
    const linked = (item) => item.project_id == null || known.has(item.project_id);

    for (const p of projects) {
      check(p.id && isText(p.name, 120), "Backup contains an empty or >120-char project name.");
      check(isText(p.code, 8), "Backup contains an empty or >8-char project code.");
      check(isNote(p.description), "Backup contains a project description exceeding 4,000 characters.");
      check(isColor(p.color), `Backup project ('${p.name}') has an invalid HEX color.`);
      check(PROJECT_STATUSES.includes(p.status), `Backup project ('${p.name}') has an unknown status.`);
      check(p.start_date == null || isPlannerDate(p.start_date), "Backup project start date is outside 2026-12-01 ~ 2027-12-31.");
      check(p.target_date == null || isPlannerDate(p.target_date), "Backup project target date is outside 2026-12-01 ~ 2027-12-31.");
      check(
        !p.start_date || !p.target_date || p.target_date >= p.start_date,
        `Backup project ('${p.name}') target date is earlier than start date.`
      );
    }
    for (const p of plans) {
      check(p.id && isText(p.title, MAX_TITLE_CHARS), "Backup contains an empty or >200-char task title.");
      check(isText(p.category, 40), "Backup contains an empty or >40-char category.");
      check(isNote(p.note), "Backup contains a task note exceeding 4,000 characters.");
      check(PLAN_STATUSES.includes(p.status) && PRIORITIES.includes(p.priority), `Backup task ('${p.title}') has an unknown status or priority.`);
      check(isPlannerDate(p.date), `Backup contains a task date (${p.date}) outside 2026-12-01 ~ 2027-12-31.`);
      check(linked(p), `Backup task ('${p.title}') references unknown project (${p.project_id}).`);
    }
    for (const g of goals) {
      check(g.id && isText(g.title, MAX_TITLE_CHARS), "Backup contains an empty or >200-char goal title.");
      check(isNote(g.note), "Backup contains a goal note exceeding 4,000 characters.");
      check(
        Number.isInteger(g.quarter) && g.quarter >= 0 && g.quarter <= 4 &&
          Number.isInteger(g.progress) && g.progress >= 0 && g.progress <= 100,
        "Backup contains an invalid quarter (0~4) or progress (0~100) goal."
      );
      check(linked(g), `Backup goal ('${g.title}') references unknown project (${g.project_id}).`);
    }
    for (const m of messages) {
      check(
        ["user", "assistant"].includes(m?.role) && typeof m.content === "string" && chars(m.content).length <= 10000,
        "Backup contains an invalid agent message record."
      );
    }

    const merge = (current, incoming) => {
      const byId = new Map((replace ? [] : current).map((x) => [x.id, x]));
      for (const x of incoming) byId.set(x.id, { ...byId.get(x.id), ...x });
      return [...byId.values()];
    };
    store.projects = merge(store.projects, projects);
    store.plans = merge(store.plans, plans.map((p) => ({ ...p, is_milestone: Boolean(p.is_milestone) })));
    store.goals = merge(store.goals, goals);
    if (messages.length) store.agent_messages = merge(store.agent_messages, messages);
    saveStore(store);
    return {
      imported_projects: projects.length,
      imported_plans: plans.length,
      imported_goals: goals.length,
      imported_messages: messages.length,
    };
  }

  /* ==================== REST API ==================== */

  function checkProjectDates(start, target) {
    check(start == null || isPlannerDate(start), "Project start date must be between 2026-12-01 and 2027-12-31.");
    check(target == null || isPlannerDate(target), "Project target date must be between 2026-12-01 and 2027-12-31.");
    check(!start || !target || target >= start, "Target date cannot be earlier than start date.");
  }

  function checkLink(store, projectId) {
    check(!projectId || store.projects.some((p) => p.id === projectId), "Linked project not found.");
  }

  function createProject(store, body) {
    const name = String(body.name || "").trim();
    check(name, "Please enter a project name.");
    check(chars(name).length <= MAX_PROJECT_NAME_CHARS, "Project name must be 120 characters or fewer.");
    check(isNote(body.description), "Project description must be 4,000 characters or fewer.");
    checkProjectDates(body.start_date || null, body.target_date || null);
    const code = String(body.code || "").trim();
    const project = {
      id: uid(),
      name,
      code: (code ? limitChars(code, 8) : limitChars(name.replace(/\s/g, ""), 4)).toUpperCase(),
      color: isColor(body.color) ? body.color.trim() : "#38bdf8",
      status: PROJECT_STATUSES.includes(body.status) ? body.status : "Active",
      start_date: body.start_date || null,
      target_date: body.target_date || null,
      description: cleanNote(body.description),
      created_at: nowIso(),
    };
    store.projects.push(project);
    return project;
  }

  function updateProject(project, body) {
    const next = { ...project };
    if (body.name != null) {
      next.name = String(body.name).trim();
      check(next.name, "Project name cannot be empty.");
      check(chars(next.name).length <= MAX_PROJECT_NAME_CHARS, "Project name must be 120 characters or fewer.");
    }
    if (body.code != null) {
      next.code = limitChars(String(body.code).trim(), 8).toUpperCase();
      check(next.code, "Project code cannot be empty.");
    }
    if (body.color != null) {
      check(isColor(body.color), "Invalid HEX color format.");
      next.color = body.color.trim();
    }
    if (PROJECT_STATUSES.includes(body.status)) next.status = body.status;
    if (body.start_date !== undefined) next.start_date = body.start_date || null;
    if (body.target_date !== undefined) next.target_date = body.target_date || null;
    checkProjectDates(next.start_date, next.target_date);
    if (body.description !== undefined) {
      check(isNote(body.description), "Project description must be 4,000 characters or fewer.");
      next.description = cleanNote(body.description);
    }
    Object.assign(project, next);
  }

  function createPlans(store, body) {
    const title = String(body.title || "").trim();
    check(title, "Please enter a task/plan title.");
    check(chars(title).length <= MAX_TITLE_CHARS, "Task title must be 200 characters or fewer.");
    check(isPlannerDate(body.date), "Date must be within 2026-12-01 ~ 2027-12-31.");
    const category = String(body.category || "").trim() || "Dev";
    check(chars(category).length <= 40, "Category must be 40 characters or fewer.");
    check(isNote(body.note), "Note must be 4,000 characters or fewer.");
    checkLink(store, body.project_id);
    const repeat = REPEATS.includes(body.repeat) ? body.repeat : "None";
    const dates = expandDates(body.date, repeat, body.repeat_count);
    const created = dates.map((date, i) => ({
      id: uid(),
      date,
      title: numberedTitle(title, i, dates.length),
      category,
      status: PLAN_STATUSES.includes(body.status) ? body.status : "Planned",
      priority: PRIORITIES.includes(body.priority) ? body.priority : "Medium",
      is_milestone: Boolean(body.is_milestone),
      project_id: body.project_id || null,
      note: cleanNote(body.note),
      created_at: nowIso(),
    }));
    store.plans.push(...created);
    return created;
  }

  function updatePlan(store, plan, body) {
    const next = { ...plan };
    if (body.date != null) {
      check(isPlannerDate(body.date), "Date must be within 2026-12-01 ~ 2027-12-31.");
      next.date = body.date;
    }
    if (body.title != null) {
      next.title = String(body.title).trim();
      check(next.title, "Task title cannot be empty.");
      check(chars(next.title).length <= MAX_TITLE_CHARS, "Task title must be 200 characters or fewer.");
    }
    if (body.category != null) {
      next.category = String(body.category).trim();
      check(next.category, "Category cannot be empty.");
      check(chars(next.category).length <= 40, "Category must be 40 characters or fewer.");
    }
    if (PLAN_STATUSES.includes(body.status)) next.status = body.status;
    if (PRIORITIES.includes(body.priority)) next.priority = body.priority;
    if (body.is_milestone != null) next.is_milestone = Boolean(body.is_milestone);
    if (body.project_id !== undefined) {
      checkLink(store, body.project_id);
      next.project_id = body.project_id || null;
    }
    if (body.note !== undefined) {
      check(isNote(body.note), "Note must be 4,000 characters or fewer.");
      next.note = cleanNote(body.note);
    }
    Object.assign(plan, next);
  }

  function writeGoal(store, goal, body) {
    const next = { ...goal };
    if (body.title != null || !goal.title) {
      next.title = String(body.title || "").trim();
      check(next.title, goal.title ? "Goal title cannot be empty." : "Please enter a goal title.");
      check(chars(next.title).length <= MAX_TITLE_CHARS, "Goal title must be 200 characters or fewer.");
    }
    if (body.quarter != null) next.quarter = Number(body.quarter);
    if (body.progress != null) next.progress = Number(body.progress);
    check(Number.isInteger(next.quarter) && next.quarter >= 0 && next.quarter <= 4, "Quarter must be between 0 (Annual) and 4.");
    check(Number.isInteger(next.progress) && next.progress >= 0 && next.progress <= 100, "Progress must be between 0 and 100.");
    if (body.project_id !== undefined) {
      checkLink(store, body.project_id);
      next.project_id = body.project_id || null;
    }
    if (body.note !== undefined) {
      check(isNote(body.note), "Goal note must be 4,000 characters or fewer.");
      next.note = cleanNote(body.note);
    }
    Object.assign(goal, next);
  }

  function monthCalendar(store, year, month, params) {
    const supported =
      (year === HACKMAS_YEAR && month === 12) || (year === TARGET_YEAR && month >= 1 && month <= 12);
    check(supported, "Supported calendar months are 2026-12 and 2027-01 through 2027-12.");
    const projectId = params.get("project_id");
    const milestoneOnly = params.get("milestone_only") === "true";
    return {
      year,
      month,
      first_weekday: weekdayOf(makeDate(year, month, 1)),
      days_in_month: daysInMonth(year, month),
      holidays: holidaysForYearMonth(year, month),
      plans: sortPlans(store.plans)
        .filter(
          (p) =>
            yearOf(p.date) === year &&
            monthOf(p.date) === month &&
            (!projectId || p.project_id === projectId) &&
            (!milestoneOnly || p.is_milestone)
        )
        .map(publicPlan),
    };
  }

  function route(store, method, parsed, body) {
    const params = parsed.searchParams;
    const [, resource, id, sub] = parsed.pathname.split("/").filter(Boolean);
    const at = `${method} ${resource}${id ? "/:id" : ""}${sub ? `/${sub}` : ""}`;
    const pick = (list, label) => {
      const found = list.find((x) => x.id === id);
      check(found, `${label} not found.`);
      return found;
    };

    switch (`${method} ${parsed.pathname}`) {
      case "GET /api/auth/status":
        return { auth_enabled: false, authenticated: true };
      case "GET /api/config":
        return { app_version: APP_VERSION, auth_enabled: false, llm_mode: "demo-browser" };
      case "GET /api/summary":
      case "GET /api/2027/summary":
        return computeSummary(store);
      case "POST /api/agent/assist":
        return assist(store, body);
      case "GET /api/agent/history":
        return store.agent_messages.slice(-60);
      case "DELETE /api/agent/history":
        store.agent_messages = [];
        return null;
      case "POST /api/import/json":
        return importBackup(store, body, (params.get("mode") || "").toLowerCase() === "replace");
    }

    switch (at) {
      case "GET projects":
        return listOverviews(store);
      case "POST projects":
        return buildProjectOverview(store, createProject(store, body));
      case "GET projects/:id":
        return {
          overview: buildProjectOverview(store, pick(store.projects, "Project")),
          plans: sortPlans(store.plans.filter((p) => p.project_id === id)).map(publicPlan),
          goals: sortGoals(store.goals.filter((g) => g.project_id === id)).map(publicGoal),
        };
      case "PUT projects/:id": {
        const project = pick(store.projects, "Project");
        updateProject(project, body);
        return buildProjectOverview(store, project);
      }
      case "DELETE projects/:id":
        pick(store.projects, "Project");
        store.projects = store.projects.filter((p) => p.id !== id);
        for (const item of [...store.plans, ...store.goals]) {
          if (item.project_id === id) item.project_id = null;
        }
        return null;
      case "GET plans":
        return sortPlans(store.plans).map(publicPlan);
      case "POST plans":
        return createPlans(store, body).map(publicPlan);
      case "PUT plans/:id":
        updatePlan(store, pick(store.plans, "Task/plan"), body);
        return publicPlan(pick(store.plans, "Task/plan"));
      case "PATCH plans/:id/status": {
        const plan = pick(store.plans, "Task/plan");
        check(PLAN_STATUSES.includes(body?.status), "Unknown task status.");
        plan.status = body.status;
        return publicPlan(plan);
      }
      case "DELETE plans/:id":
        pick(store.plans, "Task/plan");
        store.plans = store.plans.filter((p) => p.id !== id);
        return null;
      case "GET goals":
        return sortGoals(store.goals).map(publicGoal);
      case "POST goals": {
        const goal = { id: uid(), quarter: 1, title: "", progress: 0, project_id: null, note: null };
        writeGoal(store, goal, body);
        store.goals.push({ ...goal, created_at: nowIso() });
        return goal;
      }
      case "PUT goals/:id":
        writeGoal(store, pick(store.goals, "Goal"), body);
        return publicGoal(pick(store.goals, "Goal"));
      case "DELETE goals/:id":
        pick(store.goals, "Goal");
        store.goals = store.goals.filter((g) => g.id !== id);
        return null;
    }
    if (method === "GET" && resource === "calendar") {
      return monthCalendar(store, Number(id), Number(sub), params);
    }
    throw new Error(`Unsupported static demo endpoint: ${method} ${parsed.pathname}`);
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
      const body = options.body ? JSON.parse(options.body) : null;
      let data = route(store, method, parsed, body);
      const headers = new Headers();
      if (method === "POST" && parsed.pathname === "/api/plans") {
        headers.set("x-created-count", String(data.length));
        data = data[0];
      }
      if (method !== "GET") saveStore(store);
      return { data, headers };
    },

    exportBlob(url) {
      const store = loadStore();
      const parsed = new URL(url, window.location.origin);
      if (parsed.pathname === "/api/export/ics") {
        return new Blob([buildIcs(store, parsed.searchParams)], { type: "text/calendar;charset=utf-8" });
      }
      if (parsed.pathname === "/api/export/json") {
        return new Blob([JSON.stringify(buildBackup(store), null, 2)], { type: "application/json;charset=utf-8" });
      }
      throw new Error("Unsupported export endpoint in static demo.");
    },
  };
})();
