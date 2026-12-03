# Mọi việc bắt đầu từ spec, và làm tiếp qua nhiều session (Spec Lineage & Resume) — Design

Ngày: 2026-12-03 · Trạng thái: chờ duyệt (đã qua soát độc lập) · Quy mô: dự án (Rust + MCP + web + skill + tài liệu)

Tiền đề: thiết kế `2026-12-03-evidence-coverage-design.md` (gọi tắt **Evidence**) đã được triển khai và merge. Thiết kế này dùng lại trạng thái yêu cầu, bản ghi `completion` / `confirmation` và `verify_commit` của nó.

Tham khảo: [OpenSpec](https://openspec.dev/docs/overview) (spec sống + delta), [Kiro specs](https://kiro.dev/docs/specs/) (bugfix spec), [Anthropic: harness cho agent chạy dài](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents).

## 1. Mục đích

Evidence trả lời "đã làm đúng yêu cầu chưa". Còn hai lỗ hổng:

- **Việc nhỏ không có spec.** Bug fix, đổi config, nâng dependency hiện đi đường "plain plan" không gắn với yêu cầu nào. Agent tự diễn giải việc cần làm, dễ lệch, dễ kéo dài, và không có gì để đối chiếu.
- **Session sau không biết session trước dừng ở đâu.** Plan dài chạy qua nhiều session; khi người dùng nói "làm tiếp", agent dựa vào trí nhớ hội thoại hoặc ghi chú tự viết, tức lại là lời khai.

Nguyên tắc thứ hai của dự án, đứng cạnh nguyên tắc của Evidence:

> **Mọi công việc đều bắt đầu từ một spec đã chốt. Spec là đầu vào cố định; plan, task, bug fix và việc làm tiếp đều truy được về nó.**

Định vị gộp của sản phẩm: *mọi việc agent làm đều truy được về một yêu cầu trong spec, và có bằng chứng.*

Thị trường: "spec là nguồn sự thật" đã là khẩu hiệu của OpenSpec; Kiro có bugfix spec; nhiều công cụ handoff bằng file. Chưa công cụ nào nối spec, mọi thay đổi (kể cả bug) và bằng chứng thành một chuỗi, rồi dùng chính chuỗi đó để session sau làm tiếp. Đó là phần thiết kế này thêm vào.

## 2. Mục tiêu / Không làm / Thất bại nếu

**Mục tiêu**
- Mọi plan tạo mới qua MCP đều gắn với spec theo một trong ba đường (§3).
- **Spec nhỏ**: việc không khớp yêu cầu nào có spec riêng, tạo bằng một lời gọi, không cần viết plan (§4).
- **Plan sửa lỗi**: bug khớp một yêu cầu đã có thì trỏ tới yêu cầu đó; yêu cầu tụt trạng thái cho đến khi sửa xong có bằng chứng (§5).
- **Nhật ký thay đổi spec**: spec đã chốt mà đổi thì phải có lý do, và bằng chứng cũ của yêu cầu bị đổi không còn được tính (§6).
- **Làm tiếp**: một bản tóm tắt suy ra từ file và bằng chứng cho biết đang ở đâu, làm gì tiếp, và những gì cần kiểm lại (§7).
- Web hiển thị quan hệ spec ↔ plan ↔ bug, và điểm làm tiếp (§8).
- README (en + vi) và trang giới thiệu viết lại theo định vị gộp (§9).

**Không làm (v1)**
- Không viết bộ cài cho Codex / Gemini CLI / Cursor. Chúng dùng được MCP và lệnh `plan-atlas resume`; skill và hook riêng để sau.
- Không tự đoán bug thuộc yêu cầu nào. Agent đề xuất, người dùng xác nhận trong hội thoại.
- Không thêm hook `SessionStart` để tự bơm ngữ cảnh. Việc gọi "làm tiếp" do skill điều khiển.
- Không cho plan sửa lỗi trỏ sang dự án khác, hoặc trỏ tới yêu cầu của hai tính năng khác nhau.
- Không tự chuyển spec nhỏ thành tính năng đầy đủ; chỉ cảnh báo khi nó phình ra.
- Không đồng bộ với issue tracker. Không cho sửa nội dung spec trên web.
- Không chuyển đổi plan cũ: plan không gắn spec vẫn đọc được, mang nhãn "chưa gắn spec".

**Thất bại nếu**
- Tạo được plan mới qua MCP mà không gắn với spec nào.
- Spec nhỏ tốn hơn một lời gọi tool và một lần người dùng đồng ý để bắt đầu làm.
- Bản tóm tắt làm tiếp chứa thông tin không suy ra được từ file trong kho, bằng chứng hoặc repo git (không dựa vào trí nhớ hay tự thuật của agent, trừ ghi chú handoff được đánh dấu rõ là ghi chú).
- Một yêu cầu vẫn `verified` trong khi có plan sửa lỗi đang mở cho nó (kể cả khi người dùng đã xác nhận tay), hoặc sau khi nội dung của nó bị đổi mà chưa có bằng chứng mới.
- Plan cũ bị hỏng, đổi ID, hoặc không mở được.
- Vượt ngân sách: RAM rảnh ≤ 40 MB với 1.000 plan, JS gzip ≤ 200 KB, binary ≤ 20 MB.

## 3. Ba đường vào

Skill `plan-atlas` quyết định ngay khi bắt đầu một việc, theo thứ tự:

| Việc | Đường | Tạo bằng |
|---|---|---|
| Hành vi mới người dùng thấy được, hoặc việc nhiều bước | **Tính năng** (như hiện nay) | `create_feature`, rồi `create_plan` + `feature_id` |
| Sửa một hành vi lệch khỏi yêu cầu đã có trong một spec | **Plan sửa lỗi** | `create_plan` + `fixes` |
| Còn lại: bug ở chỗ chưa có yêu cầu, config, dependency, dọn dẹp | **Spec nhỏ** | `create_feature` + `kind: "small"` |

- Trước khi chọn, agent tìm yêu cầu liên quan bằng `list_features` / `search_plans` và nêu đề xuất cho người dùng: "việc này khớp `FEAT-shop-003/FR-002`" hoặc "không khớp yêu cầu nào, tôi tạo spec nhỏ". Người dùng đồng ý rồi mới tạo.
- `create_plan` không có `feature_id` và không có `fixes` bị **từ chối**, thông báo nêu ba đường trên. Plan do Claude Code plan mode sinh ra cũng theo luật này: sau khi được duyệt, agent chọn đường rồi mới đăng ký.
- Nhập plan từ file (`plan-atlas import`, nút Import, `~/.claude/plans`) giữ nguyên, không đòi spec. Các plan đó là **chưa gắn spec**.

## 4. Spec nhỏ

Mục đích: chốt đầu vào của một việc nhỏ trong vài dòng để agent không lệch và không bịa, với chi phí thấp nhất.

### 4.1 Định dạng

Là một thư mục tính năng bình thường (`NNN-tên/spec.md`), frontmatter thêm `kind: small` (thiếu trường này nghĩa là `feature`).

```markdown
---
id: FEAT-shop-014            # server gán
kind: small
title: Nâng axum lên 0.8
status: active
track: { proposed: [], reasons: { clarify: "spec nhỏ", checklist: "spec nhỏ", analyze: "spec nhỏ" }, confirmed: true }
---
# Spec: Nâng axum lên 0.8
## Problem
Vì sao cần làm, hiện trạng, cách tái hiện nếu là bug.
## Requirements
- **FR-001**: Dự án build và chạy với axum 0.8.
- **FR-002**: Mọi route hiện có trả về như trước.
## Out of scope
- Không đổi hành vi API. Không nâng crate khác.
```

- Bắt buộc có ít nhất một yêu cầu `FR-xxx`; thiếu thì `create_feature` từ chối. Đây là "đầu vào cố định".
- Thiếu mục `Out of scope` thì cảnh báo (`Warning`), không từ chối.
- Dùng chung dãy số `NNN` và dạng ID `FEAT-<dự-án>-NNN` với tính năng.

### 4.2 Tạo và làm

`create_feature` thêm tham số tuỳ chọn `kind` (`"feature"` mặc định, `"small"`). Với `small`, trong cùng lời gọi server:

1. ghi `spec.md` với `status: active` và track đã xác nhận như ví dụ trên (không có bước tuỳ chọn, không cần xác nhận đường đi);
2. tự sinh `plan.md` gồm **một task** `TASK-001: <tiêu đề spec>`, `status: todo`, `complexity: 2`, `covers` = mọi mã `FR` / `SC` của spec;
3. trả về tính năng kèm `plan_id`.

Sau đó agent chỉ cần `start_task` → làm → `complete_task` kèm bằng chứng → `record_converge`. Người dùng không phải duyệt plan nào. Nếu việc phình ra, agent thêm task bằng `update_plan` như thường.

Skill yêu cầu: trước khi gọi `create_feature`, agent trình spec nhỏ cho người dùng trong hội thoại và nhận đồng ý. Đó là lần chốt đầu vào.

### 4.3 Hành vi kế thừa

Vì là thư mục tính năng, spec nhỏ có sẵn bản đồ luồng, Coverage, cổng converge và bằng chứng của Evidence mà không cần logic riêng: các bước Specify, Plan, Tasks hiện `done` ngay sau khi tạo, bước tuỳ chọn hiện `skipped`.

Spec nhỏ cũng theo cổng converge của Evidence: nó là việc đang mở cho đến khi mọi yêu cầu `verified`. Việc không có lệnh kiểm tra nào (hoặc làm bằng agent không có hook) được đóng bằng xác nhận tay trên tab Coverage; spec nhỏ có tối đa vài yêu cầu nên đây là vài cú bấm. Đây là hệ quả được chấp nhận: việc chưa có gì chứng minh thì vẫn hiện là chưa xong (*quyết định của người viết*).

Cảnh báo `small_spec_grew` (không chặn) khi spec nhỏ có hơn 3 yêu cầu hoặc plan có hơn 5 task: nên tách thành tính năng đầy đủ.

## 5. Plan sửa lỗi

### 5.1 Định dạng và tạo

`create_plan` thêm tham số tuỳ chọn `fixes`: danh sách tham chiếu yêu cầu dạng `<feature_id>/<mã>`, ví dụ `["FEAT-shop-003/FR-002"]`.

- Mỗi tham chiếu phải tồn tại: tính năng thuộc cùng dự án và spec của nó có mã đó. Mọi tham chiếu trong một plan phải cùng một tính năng. Sai thì từ chối.
- Không dùng cùng lúc `fixes` và `feature_id`.
- Server ghi vào frontmatter của plan trường `fixes: [FEAT-shop-003/FR-002]` (server quản lý, như `id`, `project`). `update_plan` giữ nguyên trường này, không cho agent đổi.
- Plan nằm phẳng trong thư mục dự án như plain plan hiện nay, giữ nguyên định dạng 5 mục. Nội dung có thể rất ngắn: mô tả bug, cách tái hiện, một task.
- Trong plan sửa lỗi, **mọi task đều được coi là cover mọi yêu cầu trong `fixes`**; trường `covers` của task không được dùng để suy trạng thái (*quyết định của người viết*: plan sửa lỗi nhỏ, và cách này không để lọt yêu cầu nào đứng ngoài việc sửa).

### 5.2 Tác động lên tính năng gốc

Khi plan sửa lỗi được tạo, trong cùng thao tác:

1. với mỗi yêu cầu được trỏ tới, ghi một bản `confirmation` với `confirmed: false` (thu hồi xác nhận tay, nếu có);
2. nếu tính năng gốc đang `converged`, chuyển về `active`;
3. lập chỉ mục lại tính năng gốc.

Suy trạng thái yêu cầu (mở rộng hàm của Evidence §5.2), không thêm trạng thái mới:

- Plan sửa lỗi **đang mở** = có task chưa `done`, hoặc không có task nào. Yêu cầu có plan sửa lỗi đang mở luôn là `planned`. Luật này đứng **trên** mọi dòng của bảng Evidence §5.2, kể cả xác nhận tay.
- Khi mọi plan sửa lỗi của yêu cầu đã xong: tập task cover yêu cầu gồm task của plan chính **và** mọi task của các plan sửa lỗi đó, rồi áp bảng Evidence như thường. Sửa xong không bằng chứng → `claimed`; mọi task sửa có kiểm tra chạy qua → `verified` trở lại.
- Xác nhận tay một yêu cầu đang có plan sửa lỗi mở bị từ chối (API trả 400 kèm lý do; nút Xác nhận trên web bị vô hiệu kèm chú thích).

Mỗi dòng yêu cầu trong `coverage` thêm `fix_plans`: id các plan sửa lỗi trỏ tới nó, để giao diện ghi "đang sửa lỗi" khi còn plan chưa xong.

Sau khi sửa xong, agent gọi `record_converge` cho **tính năng gốc**; tính năng `converged` lại theo đúng cổng của Evidence §6.

Lập chỉ mục: mỗi lần một plan có `fixes` được lập chỉ mục hoặc bị xoá, tính năng được trỏ tới cũng được lập chỉ mục lại. SQLite lưu tính năng đích của plan để tra nhanh (schema lên v6); không quét thư mục dự án mỗi lần nạp tính năng.

## 6. Nhật ký thay đổi spec

Spec là đầu vào cố định, nên mỗi lần đổi sau khi đã chốt phải nhìn thấy được.

- "Đã chốt" = thư mục tính năng **đã có `plan.md`**. Spec là đầu vào của plan, nên từ lúc có plan thì spec được coi là cố định. Điều kiện này không đảo ngược được qua MCP (khác với `track.confirmed`, vốn bị đặt lại khi đề xuất lại đường đi). Spec nhỏ chốt ngay khi tạo vì plan được sinh cùng lúc. Bước clarify diễn ra trước bước plan nên các lần sửa spec của nó không bị ghi nhật ký (*quyết định của người viết*).
- `update_spec` thêm tham số `reason`. Với spec đã chốt, thiếu `reason` thì từ chối. Với spec chưa chốt, `reason` không bắt buộc và không ghi nhật ký. Các bước sau plan (checklist, analyze, converge) khi sửa spec đều phải kèm lý do.
- Server so danh sách yêu cầu trước và sau theo mã, rồi nối vào frontmatter:

```yaml
changes:
  - { at: 2026-12-05T09:14:00+07:00, reason: "Khách đổi giới hạn từ 2000 xuống 1000 ký tự",
      added: [FR-007], removed: [], changed: [FR-002] }
```

  `changed` = cùng mã, khác nội dung (so sau khi cắt khoảng trắng). Lần sửa không đụng tới yêu cầu nào vẫn được ghi với ba danh sách rỗng.
- Yêu cầu trong `changed`: thu hồi xác nhận tay; và **bằng chứng có trước thời điểm đổi không còn được tính** cho yêu cầu đó. Cụ thể, một `completion` chỉ được tính cho yêu cầu R nếu `completion.at` không sớm hơn lần đổi gần nhất của R; nếu sớm hơn, task đó ở mức `claimed` đối với R. Dòng `coverage` của R thêm `changed_at`.
- Yêu cầu trong `removed`: thu hồi xác nhận tay; nó biến khỏi `coverage` vì không còn trong spec.
- Hành vi hiện có giữ nguyên: sửa nội dung spec đang `converged` đưa nó về `active`.

## 7. Làm tiếp (resume)

### 7.1 Bản tóm tắt

Một hàm thuần dựng **bản tóm tắt làm tiếp** từ những gì có trên đĩa: spec, plan, checklist, tài liệu, bằng chứng, và (khi có thư mục làm việc) repo git. Không đọc lịch sử hội thoại, không lưu trạng thái riêng.

Khi không chỉ định việc nào, bản tóm tắt liệt kê **việc đang mở** của dự án: plan sửa lỗi đang mở (§5.2), và tính năng / spec nhỏ chưa `converged` **mà không có plan sửa lỗi nào đang mở** (khi đang có, plan sửa lỗi đại diện cho nó, để một bug không thành hai việc); sắp theo hoạt động gần nhất (thời điểm `completion` mới nhất, không có thì ngày tạo). Mỗi mục có id, loại (`feature` / `small` / `fix`; `unlinked` chỉ xuất hiện khi chỉ định id), tiêu đề, bước hiện tại, số task xong / tổng.

Plan chưa gắn spec không nằm trong danh sách việc đang mở (plan nhập từ file có thể rất nhiều), nhưng vẫn làm tiếp được khi chỉ định id: loại `unlinked`, không có phần `spec`.

Khi chỉ định một tính năng đang có plan sửa lỗi mở, phần chi tiết thêm `open_fixes` (id các plan đó) và chỉ dẫn làm plan sửa lỗi trước.

Khi chỉ định một việc (hoặc dự án chỉ có đúng một việc đang mở), bản tóm tắt thêm phần chi tiết:

| Phần | Nội dung |
|---|---|
| `spec` | id, tiêu đề, loại, đường dẫn `spec.md`; các mục trong nhật ký thay đổi (§6) xảy ra sau `completion` mới nhất |
| `step` | bước hiện tại của bản đồ luồng |
| `progress` | task xong / tổng; vị trí theo nhóm (xem dưới) |
| `in_progress` | task đang `in_progress`, kèm đường dẫn ghi chú handoff nếu có (§7.3) |
| `last_done` | 3 task hoàn thành gần nhất: id, thời điểm, mức bằng chứng, `note` |
| `next` | các task `todo` đã đủ điều kiện (mọi `depends_on` đã `done`), theo thứ tự trong plan |
| `truth_check` | những gì cần kiểm lại (xem dưới) |
| `instructions` | danh sách câu chỉ dẫn cố định (§7.2) |

**Vị trí theo nhóm:** nhóm task theo trường `story` theo thứ tự xuất hiện trong plan (task không có `story` vào nhóm `—`). `progress.groups` là danh sách `{ label, done, total }`; `progress.position` là `{ group_index, group_count, task }` trỏ tới task đầu tiên chưa `done`. Nhờ đó nói được "đang ở nhóm 3/5, task TASK-015". Plan không dùng `story` thì chỉ có một nhóm.

**`truth_check`** — chỗ lời khai và thực tế có thể lệch:
- `claimed_done`: task đã `done` nhưng ở mức `claimed`;
- `lost_commits`: commit từng được ghi `verified` mà nay không còn trong repo (kiểm lại bằng `verify_commit`, tối đa 20 commit mới nhất; chỉ khi có thư mục làm việc);
- `open_requirements`: số yêu cầu chưa `verified`, theo trạng thái;
- `gate_open` và các cờ của bản đồ luồng (`AnalysisStale`, `EvidencePending`, ...);
- `spec_changed`: có thay đổi spec sau `completion` mới nhất hay không.

### 7.2 Cách gọi

- **MCP tool mới `resume`** (tool thứ 19): tham số tuỳ chọn `id` (feature id hoặc plan id) và `project`. Trả về bản tóm tắt.
- **CLI `plan-atlas resume [ID] [--project <tên>] [--json]`**: cùng nội dung, in dạng văn bản dễ đọc hoặc JSON. Đây là đường cho agent không có skill của Plan Atlas.
- **REST `GET /api/resume?project=<tên>&id=<id>`**: cùng nội dung, không có `lost_commits` (server không có thư mục làm việc của dự án).

`instructions` là các câu cố định do server sinh theo trạng thái, ví dụ: đọc lại spec bằng `get_feature` trước khi làm; nếu `spec_changed`, đọc các thay đổi và kiểm lại task đang làm còn đúng không; với mỗi task trong `claimed_done`, chạy kiểm tra rồi hoàn thành lại kèm bằng chứng; làm tiếp task trong `in_progress` trước, sau đó tới `next[0]`; nếu có nhiều việc đang mở, hỏi người dùng muốn làm việc nào.

Skill `plan-atlas`: khi người dùng nói làm tiếp / continue / resume, hoặc bắt đầu session trong dự án có việc đang mở mà yêu cầu không nói rõ việc nào, **gọi `resume` trước mọi việc khác** và làm theo `instructions`. Khi có nhiều việc đang mở và người dùng chưa chỉ rõ, hỏi họ.

### 7.3 Đánh dấu khi dừng giữa chừng

Không thêm tool. Skill `atlas-implement` quy định: khi phải dừng trong lúc một task còn `in_progress`, agent ghi `docs/handoff-<task-id>.md` bằng `write_doc` (kèm `task_id`): đã làm gì, còn lại gì, điều gì chưa chắc. Bản tóm tắt chỉ trả về **đường dẫn** file này trong `in_progress`, đánh dấu rõ đây là ghi chú của agent, không phải sự thật đã kiểm. Plan sửa lỗi không thuộc thư mục tính năng nên không có ghi chú handoff; agent dùng `note` của `complete_task`.

Trước mỗi task, `atlas-implement` yêu cầu đọc lại nguyên văn các yêu cầu trong `covers` của task từ spec, không làm theo trí nhớ.

## 8. Web

Phác thảo các chỗ thay đổi:

```
Dự án shop
 Đang làm dở
  ● 003 Đánh giá sản phẩm      tính năng   implement   14/32   →
  ● 014 Nâng axum lên 0.8      spec nhỏ    implement    0/1    →
  ● PLAN-shop-021 Sửa giới hạn ký tự   sửa lỗi · FEAT-shop-003/FR-002   1/2   →
 Chưa gắn spec (3)            ← plan cũ và plan nhập từ file
```

```
Tính năng 003 · Đánh giá sản phẩm
 ┌ Làm tiếp: nhóm 3/5 · TASK-015 · 14/32 task ─────────────── [Sao chép câu lệnh] ┐
 │ Cần kiểm lại: 2 task chỉ có lời khai · spec đổi 1 lần sau lần làm gần nhất      │
 └─────────────────────────────────────────────────────────────────────────────────┘
```

- **Trang dự án**: khối "Đang làm dở" (danh sách việc đang mở từ `/api/resume`), và nhóm "Chưa gắn spec" có bộ đếm.
- **Trang tính năng**: dải "Làm tiếp" phía trên các tab khi tính năng chưa `converged`. Nút sao chép đưa vào clipboard một câu ngắn kiểu `Làm tiếp FEAT-shop-003 trong Plan Atlas` (theo ngôn ngữ giao diện) để dán vào agent. Thẻ và tiêu đề của spec nhỏ mang nhãn "Spec nhỏ".
- **Tab Coverage**: dòng yêu cầu hiện các plan sửa lỗi (liên kết tới plan, ghi "đang sửa lỗi" khi còn mở) và "đã đổi ngày …" khi có `changed_at`. Nút Xác nhận bị vô hiệu khi yêu cầu có plan sửa lỗi đang mở. Dải "Làm tiếp" của tính năng đang có plan sửa lỗi mở trỏ sang plan đó.
- **Tab Spec**: mục "Thay đổi sau khi chốt" liệt kê nhật ký §6 (thời điểm, lý do, mã yêu cầu); ẩn khi rỗng.
- **Trang plan**: plan sửa lỗi có dải trên cùng "Sửa cho FEAT-shop-003 / FR-002", liên kết tới tính năng và yêu cầu; plan không gắn spec có nhãn "Chưa gắn spec". Plan sửa lỗi dùng tab Flow sẵn có của plan để theo dõi.
- Chuỗi mới có đủ `en.json` và `vi.json`. Không thêm thao tác ghi nào trên web.

API: `GET /api/features/{id}` trả thêm `fix_plans` (tóm tắt các plan sửa lỗi của tính năng) và `changes`; tóm tắt tính năng thêm `kind`; `GET /api/plans/{id}` và danh sách plan trả thêm `fixes`; `GET /api/resume` như §7.2.

## 9. Skill và tài liệu

- `plan-atlas` (`assets/skill/SKILL.md.tmpl`): thay mục "Feature or plain plan?" bằng bảng ba đường ở §3; thêm mục "Làm tiếp" (§7.2); cập nhật danh sách tool (19) và luật plan mode.
- `atlas-specify`: thêm mẫu spec nhỏ (§4.1) và lúc nào dùng.
- `atlas-implement`: đọc lại yêu cầu trước mỗi task; ghi chú handoff (§7.3).
- `atlas-converge`: sau một plan sửa lỗi, chạy converge cho tính năng gốc; khi sửa spec đã chốt phải kèm `reason`.
- Không thêm skill mới (vẫn 10).
- README (en + vi) và `site/`: viết lại phần mở đầu và phần "quy trình" theo định vị gộp ở §1: hai nguyên tắc, ba đường vào, vòng bug → yêu cầu tụt trạng thái → sửa → verified, làm tiếp qua nhiều session. Cập nhật số tool (19), bảng lệnh (`resume`), định dạng plan (`fixes`), định dạng spec (`kind`, `changes`). Câu chữ cụ thể builder đề xuất, người dùng duyệt trong PR. Chỉ mô tả những gì đã chạy được.
- CHANGELOG: nêu rõ thay đổi hành vi `create_plan` (từ chối plan không gắn spec) và `update_spec` (đòi `reason` khi spec đã chốt).

## 10. Tương thích

- Plan phẳng đã có (không `feature`, không `fixes`): giữ nguyên, đọc và cập nhật được (`update_plan`, `start_task`, `complete_task`), nhãn "chưa gắn spec".
- Spec đã có không có `kind` → `feature`; không có `changes` → rỗng.
- Skill cũ còn gọi `create_plan` không gắn spec sẽ nhận lời từ chối có hướng dẫn; skill được cập nhật khi khởi chạy bản mới (cơ chế `refresh_skills` sẵn có).
- Trường mới trên kiểu đã lưu trong SQLite đều có giá trị mặc định khi thiếu.

## 11. Kiểm thử

- Ba đường vào: `create_plan` bị từ chối khi không gắn spec; chấp nhận với `feature_id`; chấp nhận với `fixes` hợp lệ; từ chối `fixes` sai tính năng, sai mã, khác dự án, hai tính năng, hoặc đi kèm `feature_id`. Import vẫn tạo được plan không gắn spec.
- Spec nhỏ: một lời gọi tạo ra spec + plan một task cover mọi yêu cầu; từ chối khi không có `FR`; bước luồng đúng; cảnh báo khi phình ra.
- Plan sửa lỗi: thu hồi xác nhận tay; tính năng `converged` về `active`; yêu cầu `verified` → `planned` → `verified`; plan sửa lỗi mở thắng cả xác nhận tay và bị từ chối khi xác nhận; plan sửa lỗi không có task vẫn là đang mở; xoá plan sửa lỗi thì tính năng gốc được tính lại; `update_plan` không đổi được `fixes`.
- Nhật ký thay đổi: đòi `reason` từ khi có `plan.md` (không phụ thuộc `track.confirmed`), không đòi trước đó; phân loại thêm / bỏ / đổi; bằng chứng trước thời điểm đổi không được tính; spec chưa chốt không ghi nhật ký.
- Làm tiếp: danh sách việc mở và thứ tự; tính năng có plan sửa lỗi mở không bị liệt kê hai lần; plan chưa gắn spec làm tiếp được theo id; vị trí theo nhóm; `next` theo `depends_on`; từng mục của `truth_check`; `lost_commits` với repo tạm; dự án một việc tự chọn; MCP, CLI và REST trả cùng nội dung (trừ `lost_commits` ở REST).
- Web: khối "Đang làm dở", dải "Làm tiếp" và nút sao chép, nhãn spec nhỏ / chưa gắn spec, plan sửa lỗi trên Coverage và trang plan, mục thay đổi spec.
- Tương thích: dữ liệu của 0.3.x và của bản Evidence nạp được không lỗi.

## 12. Để lại cho builder

- Tên kiểu, tên hàm, cách chia module; cột và chỉ mục cụ thể của schema v6.
- Câu chữ của `instructions` và của câu lệnh sao chép, miễn đủ các ý ở §7.2.
- Bố cục chi tiết của các khối web trong hệ thống style hiện có.
- Cách chia PR. Thứ tự bắt buộc: §5 và §6 (dữ liệu) trước §7 (làm tiếp), web và tài liệu sau cùng.

## 13. Sau v1

Bộ cài cho Codex và agent khác (skill dạng `AGENTS.md`, hook nếu agent hỗ trợ); hook `SessionStart` tự gợi ý làm tiếp; chuyển spec nhỏ thành tính năng; comment hai chiều trên spec; export trang tĩnh.
