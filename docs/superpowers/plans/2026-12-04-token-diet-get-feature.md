# Token diet cho `get_feature` — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Giảm lượng token mà workflow Plan Atlas đưa vào context của agent. Cách làm: (1) thêm tool nhẹ `get_requirements` để dùng cho từng task trong `atlas-implement`, (2) thêm chế độ `view: "summary"` cho `get_feature` và tool `get_doc` để lấy riêng nội dung một tài liệu. Kèm theo là một bộ đo trước/sau cho ra số liệu thật.

**Architecture:** Bộ đo được làm **trước tiên**, khi chưa đổi hành vi nào, để chụp lại baseline. Đó là một driver JSON-RPC độc lập (`examples/token_bench.rs`), chạy được trên bất kỳ binary `plan-atlas` nào (bản cũ build từ `main` trong một git worktree, hoặc bản mới). Driver seed một feature fixture xác định (deterministic), phát lại chuỗi lời gọi tool mà từng skill thực hiện, rồi ghi kích thước của mọi tool result. Script `scripts/token-bench.sh` build hai binary, chạy hai kịch bản, đếm token chính xác bằng `count_tokens` (nếu có credential) và in bảng so sánh. Phía server chỉ **thêm** chức năng: `view` mặc định là `full`, nên mọi client cũ vẫn chạy như trước.

**Tech Stack:** Rust 2024 (rmcp 3, serde, schemars), bash + jq, Anthropic `count_tokens` (qua `ant` CLI hoặc curl).

**Spec:** Cuộc trao đổi ngày 2026-12-04 (mục 1 và 2 trong bảng đề xuất tối ưu token), tóm tắt ở mục *Bối cảnh* bên dưới.

## Bối cảnh (spec tóm tắt)

- `get_feature` (`src/mcp.rs:636`) trả về `FeatureOut { feature, plan }`, gồm `body_md` của mọi section trong spec, mọi item của mọi checklist, toàn bộ nội dung mọi doc (`research.md`, `data-model.md`, `contracts/*`, `analysis.md`, `docs/*`…), evidence, coverage, cộng thêm `body_md` của mọi task trong plan.
- `atlas-implement` gọi `get_feature` **trước mỗi task** để đọc lại text của các FR/SC trong `covers`. Vì vậy chi phí xấp xỉ bằng (kích thước feature) × (số task).
- **Mục 1:** tool `get_requirements(feature_id, ids?)` chỉ trả text, state và các task cover của những requirement được hỏi.
- **Mục 2:** `get_feature` nhận thêm `view: "summary"`, chỉ trả dàn ý và metadata, không có body. Nội dung doc thì lấy riêng bằng `get_doc(feature_id, path)`.
- **Yêu cầu đo:** phải có số liệu trước/sau thật, theo từng bước của workflow, để biết tối ưu có hiệu quả hay không.

## Global Constraints

- Không phá vỡ client cũ: `get_feature` không truyền `view` phải trả **đúng từng byte** như trước. Bộ đo sẽ kiểm tra điều này.
- Tool mới là read-only và có `annotations(read_only_hint = true)`.
- `get_doc` chỉ chấp nhận các path mà `write_doc` chấp nhận (`check_doc_path`, `src/feature/ops.rs:376`). Không đọc được `spec.md`, `checklists/`, `evidence/`, không cho `..` hay path tuyệt đối.
- Tên biến, hàm và comment viết bằng tiếng Anh. Rust phải qua `cargo clippy --all-targets -- -D warnings` và `cargo fmt --check`.
- Bộ đo không gọi mạng, trừ bước đếm token chính xác. Bước đó là tùy chọn và chỉ chạy khi có credential.
- Thứ tự commit: bộ đo (Task 1–2) lên trước, mọi thay đổi hành vi (Task 3–6) đi sau, để chụp baseline từ `main`.

## Review Focus

1. `get_requirements` với id không tồn tại (`FR-999`) → không báo lỗi; id đó nằm trong `unknown`, các id hợp lệ vẫn được trả. → test `get_requirements_reports_unknown_ids` (Task 5).
2. `get_doc` với `../spec.md`, `/etc/passwd`, `evidence/x.md`, `checklists/ui.md` → tool error và không đọc file. → test `get_doc_rejects_paths_outside_docs` (Task 4).
3. `get_feature` với `view: "compact"` (giá trị không hợp lệ) → tool error rõ ràng, không âm thầm rơi về `full`. → test `get_feature_rejects_unknown_view` (Task 3).
4. Feature chưa có plan, gọi `view: "summary"` → `plan` là `null`, không panic. → test `get_feature_summary_without_plan` (Task 3).
5. Requirement đã bị sửa sau khi spec bị khóa → `get_requirements` phải trả `changed_at`, để agent biết evidence cũ không còn được tính. → assertion trong `get_requirements_returns_text_state_and_tasks` (Task 5).

---

## Kế hoạch đo (đọc trước khi làm)

Có hai lớp đo. Lớp A là bắt buộc và là thước đo chính. Lớp B tốn tiền nên phải được bạn đồng ý mới chạy.

**Lớp A — đo payload xác định (offline, lặp lại được).** Driver phát lại đúng chuỗi lời gọi tool mà skill hướng dẫn, trên cùng một fixture, rồi đo text tool result mà model thực sự nhận (`result.content[0].text`). Hai cấu hình được so:

| Cấu hình | Binary | Kịch bản |
|---|---|---|
| **before** | build từ `main` (worktree tạm) | `baseline`: chuỗi lời gọi theo skill hiện tại |
| **after** | build từ HEAD | `optimized`: chuỗi lời gọi theo skill mới |
| **compat** | build từ HEAD | `baseline`: phải trùng từng byte với **before** (trừ các trường ngày giờ đã được chuẩn hóa) |

Fixture mặc định (lấy tham số từ kích thước một feature thật cỡ vừa): 3 user story, 12 FR + 4 SC, spec khoảng 6 KB; plan có 20 task, mỗi body khoảng 400 B; 5 doc (`research.md`, `data-model.md`, `quickstart.md`, `contracts/api.md`, `analysis.md`), mỗi doc khoảng 3 KB; 1 checklist `security` 25 item. Có thể chỉnh qua `--tasks`, `--doc-bytes` để xem chi phí tăng theo quy mô thế nào: chạy thêm với `--tasks 5` và `--tasks 40`.

Đơn vị đo: **bytes** (luôn có), **ước lượng token** = `ceil(bytes/4)` (luôn có, ghi rõ là ước lượng), và **token chính xác** qua `count_tokens` với model `claude-opus-5-5`. Token chính xác được tính bằng cách trừ đi số token của một message rỗng tối thiểu (`"x"`) để bỏ phần overhead cố định.

**Tiêu chí thành công.** Đây là giả thuyết để bộ đo xác nhận hoặc bác bỏ, không phải điều đã được bảo đảm:
- Bước `implement` (20 task): token giảm **≥ 70%**.
- Tổng toàn workflow (tasks → converge): giảm **≥ 40%**.
- Cấu hình `compat`: chênh lệch **0 byte**.

Nếu không đạt, báo cáo ghi nguyên số liệu, không làm tròn theo hướng có lợi.

**Lớp B — đo end-to-end với Claude Code thật (Task 8, thủ công, tốn tiền).** Chạy `claude -p` trên cùng fixture với skill cũ và skill mới, mỗi bên 3 lần, so trung vị của `usage` (input, cache read/write, output) và `total_cost_usd`. Thêm vào đó, `scripts/session-tokens.sh` phân tích file transcript JSONL, cộng dồn kích thước tool result theo từng tool `mcp__plan-atlas__*`. Script này cũng dùng được trên các session thật hằng ngày của bạn, trước và sau khi nâng cấp.

---

## File Structure

| File | Trách nhiệm |
|---|---|
| `examples/token_bench.rs` (mới) | Driver MCP qua stdio: seed fixture, phát lại kịch bản, ghi `calls.jsonl`, `payloads/`, `summary.md` |
| `scripts/token-bench.sh` (mới) | Build binary before/after (worktree), chạy 3 cấu hình, gọi đếm token, in bảng so sánh |
| `scripts/count-tokens.sh` (mới) | Đếm token chính xác cho từng file payload (`ant` hoặc curl), ghi `tokens.tsv` |
| `scripts/session-tokens.sh` (mới) | Phân tích transcript Claude Code: usage và bytes tool result theo từng tool |
| `src/feature/brief.rs` (mới) | Struct `FeatureBrief`, `PlanBrief` và hàm dựng bản tóm tắt |
| `src/feature/mod.rs` | `pub mod brief;` |
| `src/feature/ops.rs` | `get_doc_op` (dùng lại `check_doc_path`, `safe_feature_dir`) |
| `src/mcp.rs` | `GetFeatureArgs` + `FeatureView`; tool `get_doc`, `get_requirements` |
| `tests/mcp.rs` | Test cho 3 thay đổi; số tool 19 → 21 |
| `assets/skills/atlas-implement/SKILL.md`, `atlas-tasks/SKILL.md`, `atlas-converge/SKILL.md`, `assets/skill/SKILL.md.tmpl` | Dùng `view: "summary"`, `get_doc`, `get_requirements` |
| `README.md`, `README.vi.md`, `CHANGELOG.md` | 21 tool, liệt kê tool mới |
| `docs/benchmarks/2026-12-token-diet.md` (mới) | Báo cáo kết quả đo (Task 7) |

---

### Task 1: Driver đo payload `token_bench` (chưa đổi hành vi)

**Files:**
- Create: `examples/token_bench.rs`

**Interfaces:**
- Produces (CLI): `cargo run --example token_bench -- --bin <PATH> --scenario <baseline|optimized> --out <DIR> [--tasks N=20] [--doc-bytes B=3000] [--seed-only --home <DIR>]`
- Produces (file): `<DIR>/calls.jsonl`, mỗi dòng `{"seq":u32,"step":"tasks|checklist|analyze|implement|converge","tool":str,"args_bytes":u64,"result_bytes":u64,"est_tokens":u64,"is_error":bool}`; `<DIR>/payloads/<seq:03>-<tool>.txt` (text tool result, đã chuẩn hóa ngày giờ); `<DIR>/summary.md` (bảng theo step: calls, result_bytes, est_tokens, tổng).
- Mã thoát: `0` khi mọi lời gọi thành công, `1` khi có lời gọi lỗi (ví dụ chạy `optimized` trên binary cũ).

- [ ] **Step 1: Viết driver.** Chỉ dùng `std`, `serde_json`, `tempfile` (đều đã có trong dev-deps). Phần JSON-RPC (`initialize`, `notifications/initialized`, `tools/call`, đọc theo dòng) làm theo `tests/mcp.rs:60-162`. `PLAN_ATLAS_HOME` là thư mục tạm, cwd là một repo giả tên `bench-repo` có sẵn `.git/`.
  - Seed qua MCP, chỉ dùng các tool có trong **cả hai** phiên bản: `create_feature` → `set_track` (`proposed: ["checklist","analyze"]`, `confirmed: true`) → `create_plan` (`feature_id`) → 5 × `write_doc` → `write_checklist` (`security`). Text fixture sinh xác định bằng hàm `fn filler(seed: &str, bytes: usize) -> String`, lặp các câu tiếng Anh cố định, không dùng random. Mỗi task trong plan có `- covers: [FR-xxx, ...]` (2 FR/task, xoay vòng) và `- story: USn`.
  - Kịch bản `baseline`, theo đúng skill hiện tại:
    - `tasks`: `get_feature`, `get_plan`
    - `checklist`: `get_feature`
    - `analyze`: `get_feature`, `get_plan`, `get_constitution`
    - `implement`: `get_feature` (gate), rồi với mỗi task: `start_task`, `get_feature`, `complete_task`
    - `converge`: `get_feature`, `get_plan`, `record_converge(gaps: 0)`
  - Chuẩn hóa trước khi đo: thay mọi chuỗi khớp `\d{4}-\d{2}-\d{2}(T[0-9:.+Z-]+)?` bằng `YYYY-MM-DD`, để so byte giữa các ngày và giữa hai binary.
  - `--seed-only`: chỉ seed vào `--home` rồi thoát. Lớp B dùng tùy chọn này.

- [ ] **Step 2: Chạy trên binary hiện tại.**
  Run: `cargo build && cargo run --example token_bench -- --bin target/debug/plan-atlas --scenario baseline --out /tmp/tb1`
  Expected: thoát 0; `summary.md` có đủ 5 step; `implement` có 1 + 3×20 = 61 lời gọi.

- [ ] **Step 3: Kiểm tra tính xác định.** Chạy thêm lần nữa ra `/tmp/tb2` rồi so.
  Run: `diff -r /tmp/tb1 /tmp/tb2`
  Expected: không có khác biệt.

- [ ] **Step 4: Commit.**
  `git add examples/token_bench.rs && git commit -m "bench: add MCP payload driver for token measurements"`

### Task 2: Script đo trước/sau và đếm token chính xác

**Files:**
- Create: `scripts/token-bench.sh`, `scripts/count-tokens.sh`

**Interfaces:**
- Consumes: CLI của `token_bench` (Task 1).
- Produces: `scripts/token-bench.sh [--base <git-ref>=main] [--tasks N] [--exact] [--out DIR=target/token-bench]`, ghi ra `DIR/{before,after,compat}/` và `DIR/report.md`.
- Produces: `scripts/count-tokens.sh <run-dir>` ghi `<run-dir>/tokens.tsv` (`seq\ttool\tinput_tokens`).

- [ ] **Step 1: `count-tokens.sh`.** Theo thứ tự ưu tiên:
  - Nếu `ant auth status` có credential active: dùng `ant messages count-tokens --model claude-opus-5-5 --message '{role: user, content: "@<file>"}' --transform input_tokens -r`.
  - Nếu không mà có `ANTHROPIC_API_KEY`: dùng `curl -s https://api.anthropic.com/v1/messages/count_tokens -H "x-api-key: $ANTHROPIC_API_KEY" -H "anthropic-version: 2023-06-01" -H "content-type: application/json" -d @<body>`, với body là `{"model":"claude-opus-5-5","messages":[{"role":"user","content":<text>}]}` dựng bằng `jq -Rs`.
  - Nếu không có cả hai: thoát 3, in "no credentials: run `ant auth login` or set ANTHROPIC_API_KEY".
  - Trừ đi overhead: đếm một lần cho content `"x"`, lấy mỗi kết quả trừ giá trị đó.
  - Giới hạn tốc độ: tối đa 4 request song song (`xargs -P4`).

- [ ] **Step 2: `token-bench.sh`.**
  - `git worktree add "$TMP/base" "$BASE"`, rồi `cargo build --bin plan-atlas` trong đó. Build debug là đủ vì `build.rs` tự tạo placeholder cho web.
  - Build HEAD.
  - Chạy 3 cấu hình như bảng trong *Kế hoạch đo*. Nếu `--exact` thì gọi `count-tokens.sh` cho từng cấu hình.
  - Sinh `report.md` bằng `jq`, gồm: bảng theo step với các cột `step | before | after | Δ | Δ%` (est_tokens, và exact nếu có); dòng tổng; và dòng **compat**: số payload khác byte giữa `before` và `compat`, phải bằng 0, kèm danh sách nếu khác.
  - `trap` để xóa worktree khi thoát.

- [ ] **Step 3: Kiểm tra hiện trạng (sanity).** Lúc này HEAD chưa có tool mới.
  Run: `scripts/token-bench.sh --base HEAD`
  Expected: `compat` = 0 payload khác. Cấu hình `after` thất bại vì `optimized` chưa có tool mới; script báo "optimized scenario failed: get_requirements not found" và vẫn ghi `before`/`compat`.

- [ ] **Step 4: Chụp baseline từ `main` và lưu lại.**
  Run: `scripts/token-bench.sh --base main --tasks 20 --out target/token-bench-baseline` (thêm `--exact` nếu có credential)
  Expected: `target/token-bench-baseline/before/summary.md` tồn tại. Chép bảng `before` vào ghi chú để dùng ở Task 7.

- [ ] **Step 5: Commit.**
  `git add scripts/token-bench.sh scripts/count-tokens.sh && git commit -m "bench: add before/after token comparison scripts"`

### Task 3: `get_feature` có `view: "summary"`

**Files:**
- Create: `src/feature/brief.rs`
- Modify: `src/feature/mod.rs`, `src/mcp.rs:241-244` (args), `src/mcp.rs:293-296` (`FeatureOut`), `src/mcp.rs:636-647`, tool `get_feature` (`src/mcp.rs:~920`)
- Test: `tests/mcp.rs`

**Interfaces:**
- Produces trong `src/feature/brief.rs`:
  - `pub struct SectionOutline { pub level: u8, pub title: String, pub anchor: String, pub children: Vec<SectionOutline> }`
  - `pub struct SpecBrief { pub stories: Vec<Story>, pub requirements: Vec<Requirement>, pub needs_clarification: u32, pub has_clarifications: bool, pub sections: Vec<SectionOutline>, pub warnings: Vec<Warning> }`
  - `pub struct ChecklistCount { pub domain: String, pub title: String, pub total: u32, pub ticked: u32 }`
  - `pub struct DocRef { pub path: String, pub title: String, pub task: Option<String>, pub step: Option<Step>, pub tasks_hash: Option<String> }`
  - `pub struct FeatureBrief { pub meta: FeatureMeta, pub spec: SpecBrief, pub plan_id: Option<String>, pub checklists: Vec<ChecklistCount>, pub docs: Vec<DocRef>, pub derived: Derived, pub has_constitution: bool, pub evidence: Vec<TaskEvidence>, pub fix_plans: Vec<FixPlanSummary> }`
  - `pub struct TaskRef { pub id, name, complexity: Option<u8>, model: Option<Model>, effort: Option<Effort>, depends_on: Vec<String>, status: TaskStatus, tags: Vec<String>, story: Option<String>, covers: Vec<String>, converge: Option<u32>, gap: Option<Gap> }` (giống `Task` nhưng không có `body_md`)
  - `pub struct PlanBrief { pub id, title, tags, feature: Option<String>, fixes: Vec<String>, sections: Vec<SectionOutline>, tasks: Vec<TaskRef>, warnings: Vec<Warning> }`
  - `pub fn feature_brief(f: &Feature) -> FeatureBrief`, `pub fn plan_brief(p: &Plan) -> PlanBrief`
  - Mọi struct chỉ cần `#[derive(Debug, Serialize)]`, không export ts vì web không dùng.
- Produces trong `src/mcp.rs`: `#[derive(Deserialize, JsonSchema, Default)] #[serde(rename_all = "lowercase")] pub enum FeatureView { #[default] Full, Summary }` và `pub struct GetFeatureArgs { pub feature_id: String, pub view: Option<FeatureView> }`. Đầu ra là `#[serde(untagged)] enum FeatureOutAny { Full(FeatureOut), Summary { feature: FeatureBrief, plan: Option<PlanBrief> } }`, nên cả hai view đều có dạng `{feature, plan}`.
- Mô tả tool `get_feature` thêm câu: *"`view: "summary"` returns the same shape without section bodies, checklist items, document contents or task bodies (outlines and counts only); use get_requirements, get_doc or get_plan for the text."*

- [ ] **Step 1: Viết test lỗi.** Trong `tests/mcp.rs`, dùng `create_feature` + `create_plan` + `write_doc` + `write_checklist` như `feature_flow_over_mcp`:
  - `get_feature_summary_drops_bodies`:
    - `out["feature"]["spec"]["sections"][0].get("body_md").is_none()`
    - `out["feature"]["docs"][0]["path"] == "research.md"` và `out["feature"]["docs"][0].get("sections").is_none()`
    - `out["feature"]["checklists"]` có phần tử `{"domain":"ui","total":1,"ticked":0}` và không có key `items`
    - `out["plan"]["tasks"][0]["id"] == "TASK-001"` và `out["plan"]["tasks"][0].get("body_md").is_none()`
    - `out["feature"]["derived"]["gate_open"] == false`
    - `serde_json::to_string(&summary).len() < serde_json::to_string(&full).len() / 2`
  - `get_feature_default_view_is_full`: kết quả khi không truyền `view` == kết quả với `view: "full"`, và vẫn có `spec.sections[0].body_md`.
  - `get_feature_rejects_unknown_view`: `view: "compact"` → `is_error` hoặc JSON-RPC error. Nếu rmcp trả lỗi ở tầng protocol thì kiểm tra `resp["error"]`.
  - `get_feature_summary_without_plan`: feature mới tạo, `view: "summary"` → `out["plan"].is_null()`.

- [ ] **Step 2: Chạy test để xác nhận lỗi.**
  Run: `cargo test --test mcp get_feature_`
  Expected: FAIL (`body_md` vẫn còn, hoặc `view` bị bỏ qua).

- [ ] **Step 3: Cài đặt `brief.rs` và nối dây trong `mcp.rs`.** `ticked` đếm `items.iter().filter(|i| i.checked)`. Các struct khác chỉ chép lại field.

- [ ] **Step 4: Chạy test để xác nhận đạt, chạy cả bộ.**
  Run: `cargo test --test mcp && cargo clippy --all-targets -- -D warnings`
  Expected: PASS.

- [ ] **Step 5: Commit.**
  `git commit -am "feat(mcp): get_feature view=summary without bodies"` (nhớ `git add src/feature/brief.rs`)

### Task 4: Tool `get_doc`

**Files:**
- Modify: `src/feature/ops.rs` (thêm `get_doc_op` cạnh `write_doc_op`), `src/mcp.rs`
- Test: `tests/mcp.rs`

**Interfaces:**
- Produces: `pub struct DocOut { pub path: String, pub title: String, pub task: Option<String>, pub step: Option<Step>, pub markdown: String }` (`#[derive(Debug, Serialize)]`, trong `src/feature/ops.rs`)
- Produces: `pub fn get_doc_op(store: &Store, paths: &Paths, feature_id: &str, rel_path: &str) -> Result<DocOut, OpError>`. Các bước: `check_doc_path(rel_path)?` → `safe_feature_dir(...)` → đọc `dir.join(rel_path)`. Nếu file không tồn tại thì trả `OpError::NotFound("document not found: <path>")`. `markdown` là phần thân **sau** frontmatter (dùng `crate::mcp::split_frontmatter`, hoặc chuyển hàm này sang `crate::plan` nếu bị vướng module privacy). `title`, `task`, `step` lấy từ phần tử tương ứng trong `store.get_feature(id)?.docs`.
- Produces: tool `get_doc` (args `GetDocArgs { feature_id: String, path: String }`, read-only). Mô tả: *"Read one design or task document of a feature (paths as in write_doc). Returns {path, title, task, step, markdown}."*

- [ ] **Step 1: Viết test lỗi.**
  - `get_doc_returns_markdown`: `write_doc` với `path: "data-model.md"`, `markdown: "# Data model\n\nEntity Review.\n"`, `step: "plan"` → `get_doc` trả `markdown` chứa `"Entity Review."`, `step == "plan"`, `title == "Data model"`, và **không** chứa `"---"` của frontmatter.
  - `get_doc_rejects_paths_outside_docs`: với mỗi path trong `["../spec.md", "/etc/passwd", "spec.md", "checklists/ui.md", "evidence/x.md"]` → `is_error == true`.
  - `get_doc_missing_file_is_not_found`: `path: "quickstart.md"` khi chưa ghi file đó → `is_error`, thông báo chứa `"not found"`.
  - Sửa `tools_list_has_all_tools` (thêm `"get_doc"` vào danh sách tên và danh sách read-only) và `tool_list_has_19_tools_including_resume` (đổi thành 20, đổi tên test cho đúng).

- [ ] **Step 2: Chạy để xác nhận lỗi.**
  Run: `cargo test --test mcp get_doc`
  Expected: FAIL ("tool not found").

- [ ] **Step 3: Cài đặt `get_doc_op` và tool.**

- [ ] **Step 4: Chạy lại.**
  Run: `cargo test --test mcp && cargo test --test feature_ops`
  Expected: PASS.

- [ ] **Step 5: Commit.**
  `git commit -am "feat(mcp): add read-only get_doc tool"`

### Task 5: Tool `get_requirements`

**Files:**
- Modify: `src/mcp.rs`
- Test: `tests/mcp.rs`

**Interfaces:**
- Produces: `GetRequirementsArgs { feature_id: String, ids: Option<Vec<String>> }`. `ids` rỗng hoặc bỏ trống nghĩa là lấy mọi requirement.
- Produces: `RequirementView { id: String, text: String, state: ReqState, tasks: Vec<String>, confirmed: bool, changed_at: Option<String>, fix_plans: Vec<String> }` và `RequirementsOut { feature_id: String, requirements: Vec<RequirementView>, unknown: Vec<String> }`.
- Produces: `fn get_requirements(ctx: &Ctx, args: GetRequirementsArgs) -> Result<RequirementsOut, OpError>`. Ghép `feature.spec.requirements` (text) với `feature.derived.coverage.requirements` (state, tasks, confirmed, changed_at, fix_plans) theo `id`. Thứ tự đầu ra giữ theo thứ tự trong spec. Id được hỏi mà không tìm thấy thì cho vào `unknown`, theo thứ tự người gọi truyền.
- Tool `get_requirements`, read-only. Mô tả: *"The exact current text and coverage state of some requirements of a feature (FR-/SC- ids, e.g. a task's covers). Use it before each task instead of get_feature. Unknown ids are listed in `unknown`."*

- [ ] **Step 1: Viết test lỗi.**
  - `get_requirements_returns_text_state_and_tasks`: spec có `- **FR-001**: System MUST store reviews.` và `- **FR-002**: ...`; plan có task cover `[FR-001]`. Gọi `ids: ["FR-001"]` → `requirements.len() == 1`, `[0].text` chứa `"store reviews"`, `[0].state == "planned"`, `[0].tasks == ["TASK-001"]`, `unknown == []`. Sau đó `update_spec` đổi text FR-001 (kèm `reason`), gọi lại → `[0]["changed_at"]` là string.
  - `get_requirements_reports_unknown_ids`: `ids: ["FR-002", "FR-999"]` → 1 requirement (`FR-002`), `unknown == ["FR-999"]`, `is_error == false`.
  - `get_requirements_all_when_ids_omitted`: không có `ids` → độ dài bằng số FR + SC trong spec.
  - Đổi số tool trong 2 test tool-list thành 21, thêm `"get_requirements"` vào danh sách tên và danh sách read-only.

- [ ] **Step 2: Chạy để xác nhận lỗi.**
  Run: `cargo test --test mcp get_requirements`
  Expected: FAIL.

- [ ] **Step 3: Cài đặt.**

- [ ] **Step 4: Chạy lại.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
  Expected: PASS.

- [ ] **Step 5: Commit.**
  `git commit -am "feat(mcp): add get_requirements for per-task spec reads"`

### Task 6: Cập nhật skill và tài liệu

**Files:**
- Modify: `assets/skills/atlas-implement/SKILL.md`, `assets/skills/atlas-tasks/SKILL.md`, `assets/skills/atlas-converge/SKILL.md`, `assets/skill/SKILL.md.tmpl`, `README.md:154-160`, `README.vi.md:154-160`, `CHANGELOG.md` (mục Unreleased)
- Test: `tests/assets.rs` / `tests/setup.rs` nếu có test nào kiểm tra text skill (chạy để phát hiện)

**Interfaces:**
- Consumes: `view: "summary"` (Task 3), `get_doc` (Task 4), `get_requirements` (Task 5).

Nội dung thay đổi (giữ nguyên văn phong ngắn của từng skill):
- **atlas-implement:**
  - Dòng ToolSearch thêm `mcp__plan-atlas__get_requirements`.
  - Checklist gate: `get_feature` (`feature_id`, `view: "summary"`); bảng `Checklist | Total | Ticked | Open` lấy từ `feature.checklists[].total/ticked`.
  - Thay dòng *"Before each task, re-read … (`get_feature`, `feature.spec.requirements`)"* bằng: *"Before each task, call `mcp__plan-atlas__get_requirements` (`feature_id`, `ids` = the task's `covers`) and work from that text, not from memory. Do not call `get_feature` per task."*
- **atlas-tasks:** Inputs đổi thành `get_feature` (`view: "summary"`) cho stories/FR/SC và danh sách docs; nội dung `data-model.md` và `contracts/*` lấy qua `mcp__plan-atlas__get_doc`; nội dung plan qua `get_plan`.
- **atlas-converge:**
  - Preconditions và bước 2: `get_feature` (`view: "summary"`) cho `plan`, `meta.converge` và `derived.coverage`.
  - Khi đi qua acceptance scenarios: gọi `get_feature` full **một lần mỗi vòng**; text của requirement còn mở lấy qua `get_requirements`.
- **SKILL.md.tmpl** dòng 45, 47 và 58: nhắc `view: "summary"` và liệt kê thêm `get_requirements`, `get_doc`.
- **Không đổi:** atlas-clarify, atlas-plan, atlas-checklist, atlas-analyze. Các skill này cần toàn bộ text spec nên dùng `full` là đúng.
- **README / README.vi:** 19 → 21 tool; dòng *Features* thêm `get_requirements`, `get_doc`.
- **CHANGELOG:** một dòng mô tả cả ba thay đổi, ghi rõ `view` mặc định là `full`.

- [ ] **Step 1: Sửa các file trên.**

- [ ] **Step 2: Chạy toàn bộ test.**
  Run: `cargo test`
  Expected: PASS. Nếu `tests/assets.rs` hoặc `tests/setup.rs` so khớp text skill, cập nhật kỳ vọng tương ứng.

- [ ] **Step 3: Commit.**
  `git commit -am "docs(skills): use summary view, get_doc and get_requirements"`

### Task 7: Kịch bản `optimized`, đo trước/sau và báo cáo

**Files:**
- Modify: `examples/token_bench.rs` (thêm kịch bản `optimized`)
- Create: `docs/benchmarks/2026-12-token-diet.md`

**Interfaces:**
- Consumes: CLI và định dạng `calls.jsonl` (Task 1), `token-bench.sh` (Task 2), các skill mới (Task 6).

- [ ] **Step 1: Thêm kịch bản `optimized`, phản ánh đúng skill đã sửa ở Task 6.**
  - `tasks`: `get_feature{view:summary}`, `get_plan`, `get_doc(data-model.md)`, `get_doc(contracts/api.md)`
  - `checklist`: `get_feature` (full)
  - `analyze`: `get_feature` (full), `get_plan`, `get_constitution`
  - `implement`: `get_feature{view:summary}`, rồi với mỗi task: `start_task`, `get_requirements{ids: covers}`, `complete_task`
  - `converge`: `get_feature{view:summary}`, `get_feature` (full, 1 lần), `get_plan`, `record_converge`

- [ ] **Step 2: Chạy so sánh ở 3 quy mô.**
  Run: `for n in 5 20 40; do scripts/token-bench.sh --base main --tasks $n --out target/token-bench-$n --exact; done` (bỏ `--exact` nếu không có credential)
  Expected: `compat` = 0 byte khác ở cả 3. Có `report.md` cho từng quy mô.

- [ ] **Step 3: Viết `docs/benchmarks/2026-12-token-diet.md`.**
  - Cách tái lập (lệnh ở Step 2, commit base/HEAD).
  - Bảng theo step × quy mô: before / after / Δ%, dùng token chính xác nếu có, ghi rõ khi là ước lượng.
  - So với tiêu chí thành công (implement ≥ 70%, tổng ≥ 40%, compat = 0), ghi **Đạt / Không đạt** cho từng tiêu chí.
  - Hạn chế của lớp A: không đo token do model tự sinh (lập luận, lời gọi ghi), không tính prompt cache. Lớp B bù cho phần này.

- [ ] **Step 4: Commit.**
  `git add docs/benchmarks examples/token_bench.rs && git commit -m "bench: optimized scenario and before/after report"`

### Task 8 (thủ công, tốn tiền — chỉ chạy khi bạn đồng ý): đo end-to-end bằng Claude Code

**Files:**
- Create: `scripts/session-tokens.sh`
- Modify: `docs/benchmarks/2026-12-token-diet.md` (thêm mục "Lớp B")

**Interfaces:**
- Produces: `scripts/session-tokens.sh <session.jsonl>...` in ra TSV `metric\tvalue`, gồm:
  - tổng `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens` (cộng `message.usage` của các dòng `type == "assistant"`, khử trùng theo `message.id` vì một message có thể được ghi thành nhiều dòng)
  - với mỗi tool `mcp__plan-atlas__*`: số lần gọi và tổng bytes của `tool_result` (ánh xạ `tool_use.id` → `name` từ dòng assistant, rồi cộng độ dài text `tool_result` có `tool_use_id` tương ứng ở dòng user)
- Consumes: `token_bench --seed-only --home <DIR> --tasks 5` (Task 1).

- [ ] **Step 1: Viết `session-tokens.sh` (jq) và thử trên một transcript có sẵn.**
  Run: `scripts/session-tokens.sh ~/.claude/projects/*/<một-session>.jsonl`
  Expected: in ra bảng, không lỗi jq.

- [ ] **Step 2: Chuẩn bị 2 môi trường.** Với mỗi binary (before/after): đặt `PLAN_ATLAS_HOME` riêng, chạy `token_bench --seed-only --tasks 5` (5 task chỉ sửa một file text trong repo mẫu để chi phí thấp), chạy `plan-atlas setup` của chính binary đó để cài đúng bộ skill tương ứng.

- [ ] **Step 3: Chạy 3 lần mỗi bên.**
  Lệnh: `claude -p "Implement feature FEAT-bench-repo-001 with atlas-implement, then run atlas-converge." --output-format json`
  Ghi lại `usage`, `total_cost_usd`, `session_id`. Chạy `session-tokens.sh` trên transcript của từng session.
  Expected: có 6 bộ số.

- [ ] **Step 4: Ghi trung vị, khoảng min–max và phần chênh vào báo cáo; commit.**
  `git add scripts/session-tokens.sh docs/benchmarks && git commit -m "bench: end-to-end Claude Code measurement"`

---

## Quyết định cần bạn xác nhận

1. **`view` mặc định là `full`** (an toàn cho client cũ; skill mới truyền `summary` một cách tường minh). Phương án khác là mặc định `summary`: tiết kiệm cả cho các agent không cài skill mới, nhưng là breaking change với ai đang đọc `body_md` từ `get_feature`.
2. **Lớp B (Task 8)** tốn tiền API/subscription, khoảng 6 lần chạy `claude -p`. Có thể bỏ qua và chỉ dùng lớp A cùng `session-tokens.sh` trên các session thật của bạn.
