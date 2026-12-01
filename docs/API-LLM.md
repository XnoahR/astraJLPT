# astraJLPT Public API — reference for LLMs and coding agents

> Paste this whole file into the context of an LLM or coding agent that writes code against the astraJLPT API. It is complete: the API has exactly one endpoint, described below. Do not assume any other endpoint, field, parameter, or auth scheme exists. Human-oriented docs (Indonesian): `docs/API.md`.

## Summary

- Service: astraJLPT, a JLPT (Japanese-Language Proficiency Test) practice site for the Philia Space Discord community.
- Base URL: `https://astra.philiaspace.my.id`
- One endpoint: `GET /api/public/leaderboard` → JSON.
- Read-only. No authentication: send no API key, token, or `Authorization` header.
- CORS: `Access-Control-Allow-Origin: *`. It can be called directly from browser JavaScript. Preflight (`OPTIONS`) answers `204`.
- Caching: the server reuses an answer for 60 s (`Cache-Control: public, max-age=60`). Polling more often than every 60 s returns the same data.
- Rate limit: 60 requests per minute per client IP. Above that: `429` with a `Retry-After` header (seconds).
- Privacy: rows contain only a display name and an avatar URL. There is no user id, no Discord id, and no way to look up a single user. Users who hid themselves, and blocked users, are not included.

## Request

`GET https://astra.philiaspace.my.id/api/public/leaderboard?board=<board>&level=<level>&limit=<n>&lang=<lang>`

All parameters are optional.

| Param | Allowed values | Default | Notes |
|---|---|---|---|
| `board` | `jlpt` \| `week` \| `cards` | `jlpt` | Which leaderboard. |
| `level` | `N5` \| `N4` \| `N3` \| `N2` \| `N1` (case-insensitive) | the level with the most ranked people | Only used when `board=jlpt`; ignored for other boards (response `level` is then `null`). When omitted, read the chosen level from the response `level` field. |
| `limit` | integer 1–100 | `50` | Maximum rows returned. |
| `lang` | `id` \| `en` | `id` | Language of `title`, `note`, and `rows[].display`. Indonesian by default. |

An empty parameter (`?level=`) counts as omitted. Any other value is rejected with `400`.

## Boards

| `board` | Ranks people by | Order (best first) | Window |
|---|---|---|---|
| `jlpt` | each person's best full JLPT-format mock exam at one level | higher percentage correct; on equal percentage, shorter time; then earlier finish | all time |
| `week` | number of questions answered (paper questions + exam questions + practice cards) | more answers | since Monday 00:00 WIB (UTC+7) of the current week |
| `cards` | number of Kotoba (vocabulary) and Bunpou (grammar) practice cards whose latest quiz answer was correct | more cards | all time |

`rank` uses competition ranking: equal results share a rank and the next rank is skipped (1, 2, 2, 4). On the `jlpt` board "equal" means exactly equal percentage (correct/total), so two people can share a rank even though one is listed first because of a faster time.

## Response `200`

Content-Type `application/json`. Object keys arrive in alphabetical order; do not rely on key order.

```ts
type Board = "jlpt" | "week" | "cards";

interface LeaderboardResponse {
  board: Board;
  level: "N5" | "N4" | "N3" | "N2" | "N1" | null; // null unless board === "jlpt"
  week_start: string | null;   // "YYYY-MM-DD" (WIB Monday) when board === "week", else null
  lang: "id" | "en";
  title: string;               // localized board title, e.g. "Ujian JLPT · N4"
  note: string;                // localized one-sentence explanation of the board
  url: string;                 // absolute URL of this board on the website (use for "see all" links)
  generated_at: number;        // unix time in milliseconds when the answer was built (may be up to 60 s old)
  total: number;               // number of people on the whole board (can exceed rows.length)
  rows: Row[];                 // best first, at most `limit` items, may be empty
}

interface Row {
  rank: number;                // 1-based competition rank
  name: string;                // Discord display name; not unique, can change, may contain any Unicode
  avatar: string | null;       // Discord CDN image URL, or null (show an initial instead)
  score: JlptScore | WeekScore | CardsScore; // shape depends on response.board
  display: { value: string; detail: string }; // ready-to-show localized text, same as the website
}

interface JlptScore {          // board === "jlpt"
  correct: number;             // correct answers
  total: number;               // questions in that exam (varies per exam, e.g. 75–77)
  percent: number;             // correct / total * 100, truncated to 1 decimal (77.92 -> 77.9)
  time_ms: number;             // time spent on the exam, in milliseconds
  finished_at: number;         // unix time in milliseconds
}

interface WeekScore {          // board === "week"
  answers: number;             // total this week = paper + exam + practice
  paper: number;
  exam: number;
  practice: number;
}

interface CardsScore {         // board === "cards"
  known: number;               // total = kotoba + bunpou
  kotoba: number;
  bunpou: number;
}
```

`display.value` is the big number as shown on the site: for `jlpt` the percentage rounded to a whole number with `%` (`"78%"`); for `week` and `cards` the count (`"135"`). `display.detail` is the line under the name (`"60/77 benar · 1:02:03 · 2026-11-29"`). Prefer `score` for sorting or computing, `display` for showing text as the site does.

### Example

`GET /api/public/leaderboard?board=week&limit=2&lang=en`

```json
{
  "board": "week",
  "generated_at": 1796091768000,
  "lang": "en",
  "level": null,
  "note": "Paper questions, exam questions and practice cards answered since Monday 2026-11-30 (WIB).",
  "rows": [
    {
      "avatar": "https://cdn.discordapp.com/avatars/000/abc.png?size=64",
      "display": { "detail": "paper 0 · exam 0 · practice 135", "value": "135" },
      "name": "Mavis",
      "rank": 1,
      "score": { "answers": 135, "exam": 0, "paper": 0, "practice": 135 }
    },
    {
      "avatar": null,
      "display": { "detail": "paper 64 · exam 0 · practice 12", "value": "76" },
      "name": "naoca_",
      "rank": 2,
      "score": { "answers": 76, "exam": 0, "paper": 64, "practice": 12 }
    }
  ],
  "title": "This week",
  "total": 18,
  "url": "https://astra.philiaspace.my.id/leaderboard?board=week",
  "week_start": "2026-11-30"
}
```

The names, numbers, and wording above are illustrative; real `note` and `display` texts come from the server.

## Errors

| Status | Body | When | What to do |
|---|---|---|---|
| `400` | `{"error": "<message>"}` | invalid `board`, `level`, `limit`, or `lang` | fix the parameter; the message names the allowed values |
| `429` | `{"error": "too many requests, try again later"}` + header `Retry-After: <seconds>` | more than 60 requests/minute from one IP | wait `Retry-After` seconds; cache responses |
| `500` | `{"error": "internal error"}` | server problem | retry later with backoff |
| `404` | plain text | wrong path | use exactly `/api/public/leaderboard` |

All responses from this endpoint, errors included, carry the CORS header.

## Rules for code that uses this API

1. Call only `GET https://astra.philiaspace.my.id/api/public/leaderboard`. No other endpoints exist.
2. Send no auth headers and no custom headers (custom headers only trigger needless CORS preflights).
3. Cache each `(board, level, lang)` answer for at least 60 s. For many users, call the API from your own backend and serve your cached copy, so all users do not share the 60/min limit of one IP.
4. Handle `429` by waiting `Retry-After` seconds. Never retry in a tight loop.
5. Branch on `response.board` before reading `score` fields; the shape differs per board.
6. Treat `avatar` as nullable and `rows` as possibly empty. Show `name` as plain text (escape it in HTML).
7. Do not use `name` as a unique or stable identifier, and do not try to identify or track individual users; the API intentionally exposes no ids.
8. Convert `generated_at` and `finished_at` from milliseconds (`new Date(ms)` in JavaScript). Weeks and dates are WIB (UTC+7).
9. When showing a board, credit the source ("data from astraJLPT") and link to `url`.

## Minimal client (TypeScript, works in browsers and Node 18+)

```ts
const BASE = "https://astra.philiaspace.my.id";
const cache = new Map<string, { at: number; data: LeaderboardResponse }>();

export async function getLeaderboard(
  opts: { board?: Board; level?: string; limit?: number; lang?: "id" | "en" } = {},
): Promise<LeaderboardResponse> {
  const params = new URLSearchParams();
  for (const [k, v] of Object.entries(opts)) if (v !== undefined && v !== "") params.set(k, String(v));
  const key = params.toString();
  const hit = cache.get(key);
  if (hit && Date.now() - hit.at < 60_000) return hit.data;

  const res = await fetch(`${BASE}/api/public/leaderboard?${key}`);
  if (res.status === 429) {
    const wait = Number(res.headers.get("Retry-After") ?? "60");
    if (hit) return hit.data; // serve stale data instead of waiting
    throw new Error(`astraJLPT rate limit, retry in ${wait}s`);
  }
  if (!res.ok) {
    const body = await res.json().catch(() => ({}));
    throw new Error(`astraJLPT ${res.status}: ${body.error ?? res.statusText}`);
  }
  const data = (await res.json()) as LeaderboardResponse;
  cache.set(key, { at: Date.now(), data });
  return data;
}

// Usage:
// const b = await getLeaderboard({ board: "jlpt", level: "N4", limit: 10, lang: "en" });
// b.rows.forEach(r => console.log(r.rank, r.name, (r.score as JlptScore).percent));
```

## curl

```sh
curl -s 'https://astra.philiaspace.my.id/api/public/leaderboard?board=jlpt&level=N3&limit=5&lang=en'
```
