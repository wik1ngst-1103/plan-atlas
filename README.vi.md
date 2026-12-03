<div align="center">

# Plan Atlas

**Đừng chỉ xem agent làm gì, hãy xác minh nó đã làm đúng yêu cầu.**

[![CI](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml/badge.svg)](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey)
[![Website](https://img.shields.io/badge/website-wik1ngst--1103.github.io%2Fplan--atlas-3b5bdb)](https://wik1ngst-1103.github.io/plan-atlas/)

[English](README.md) · **Tiếng Việt**

</div>

<p align="center">
  <img src="docs/images/plan-document.png" alt="Một plan hiển thị dạng tài liệu trong Plan Atlas" width="900">
</p>

Plan Atlas thu thập các plan Claude Code tạo ra, sắp xếp theo dự án và trình bày mỗi plan thành một tài liệu có cấu trúc, kèm danh sách việc có thể theo dõi. Trong lúc Claude làm việc, ứng dụng cho biết việc nào đang được thực hiện và từng trợ lý (subagent) đang làm gì, bằng ngôn ngữ dễ hiểu cả với người không chuyên kỹ thuật. Mỗi yêu cầu của một tính năng có trạng thái suy ra từ bằng chứng (commit có thật, lệnh kiểm tra thấy chạy qua, xác nhận của chính bạn), không từ lời agent nói đã xong. Toàn bộ chạy trên máy của bạn, từ một file thực thi duy nhất.

## Mục lục

- [Tính năng](#tính-năng)
- [Cài đặt](#cài-đặt)
- [Bắt đầu](#bắt-đầu)
- [Sử dụng](#sử-dụng)
- [Cài Plan Atlas thì nó làm gì](#cài-plan-atlas-thì-nó-làm-gì)
- [Tích hợp Claude Code](#tích-hợp-claude-code)
- [Cấu hình](#cấu-hình)
- [Định dạng plan](#định-dạng-plan)
- [Kiến trúc](#kiến-trúc)
- [Bảo mật và quyền riêng tư](#bảo-mật-và-quyền-riêng-tư)
- [Đóng góp](#đóng-góp)
- [Giấy phép](#giấy-phép)

## Tính năng

- **Kho plan tập trung.** Plan của mọi dự án nằm ở một nơi, phân nhóm theo dự án. Plan có sẵn trong `~/.claude/plans` được nhập tự động; plan lưu ở nơi khác có thể nhập theo file hoặc thư mục. File gốc không bao giờ bị sửa.
- **Quy trình theo spec.** Với việc người dùng nhìn thấy, Claude đi theo đặc tả, lập kế hoạch, chia việc, thực hiện và hội tụ, kèm các bước tùy chọn làm rõ, checklist, phân tích. Spec, plan, checklist và ghi chú viết trong lúc làm việc được lưu chung theo từng tính năng. Xem [Plan Atlas cài gì](#cài-plan-atlas-thì-nó-làm-gì).
- **Độ phủ dựa trên bằng chứng.** Claude hoàn thành một việc kèm các commit đã tạo và nguyên văn các lệnh kiểm tra đã chạy. Plan Atlas tra commit trong git, đối chiếu từng lệnh kiểm tra với kết quả lệnh mà hook đã thấy, rồi gắn nhãn từng bằng chứng là quan sát được hoặc tự khai. Tab Độ phủ hiện mỗi yêu cầu là chưa có task, đang làm, chỉ khai, đã thay đổi hoặc đã xác minh, và bạn có thể tự xác nhận từng yêu cầu. Tính năng chỉ hội tụ khi mọi yêu cầu đã xác minh. Xem [Bằng chứng và độ phủ](#bằng-chứng-và-độ-phủ).
- **Bản đồ luồng của tính năng.** Mỗi tính năng có tab Luồng cho thấy bước hiện tại, tài liệu mỗi bước sinh ra và các vòng hội tụ. Tick checklist và xác nhận các bước được đề xuất ngay trên web.
- **Plan dạng tài liệu.** Cấu trúc thống nhất (Tổng quan, Yêu cầu & phạm vi, Phân tích kỹ thuật, Chia nhỏ công việc, Rủi ro & phương án lùi), kèm mục lục theo sát vị trí đang đọc.
- **Theo dõi công việc.** Mỗi việc có trạng thái, độ khó từ 1 đến 5, model và mức suy nghĩ được khuyến nghị. Cập nhật bằng kéo thả trên bảng công việc.
- **Sơ đồ luồng.** Mỗi plan có tab Luồng cho thấy việc nào phụ thuộc việc nào, việc nào chạy song song được và chuỗi dài nhất.
- **Hoạt động trực tiếp.** Biết Claude đang làm việc nào và từng trợ lý đang làm gì, hiển thị ngay dưới plan tương ứng. Lệnh gốc có thể xem khi cần.
- **Bản đồ kiến thức.** Chủ đề lấy từ một bộ phân loại dùng chung, có thể chỉnh sửa. Đồ thị thể hiện quan hệ phụ thuộc và chủ đề chung giữa các plan.
- **Tìm kiếm.** Tìm toàn văn trong plan, việc và chủ đề, không phân biệt dấu tiếng Việt.
- **Giao diện song ngữ.** Tiếng Anh và tiếng Việt, tự chọn theo ngôn ngữ trình duyệt.
- **Gọn nhẹ.** Một file khoảng 9 MB, dùng khoảng 16 MB bộ nhớ khi rảnh với 1.000 plan.

## Cài đặt

> Bản dựng sẵn được phát hành từ phiên bản v0.1.0.

| Nền tảng | Lệnh |
|---|---|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/wik1ngst-1103/plan-atlas/releases/latest/download/plan-atlas-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/wik1ngst-1103/plan-atlas/releases/latest/download/plan-atlas-installer.ps1 \| iex"` |
| Homebrew | `brew install wik1ngst-1103/tap/plan-atlas` |
| npm | `npm install -g plan-atlas` |

Cần cài toàn cục. Không hỗ trợ chạy qua `npx`, vì Claude Code cần một đường dẫn cố định tới file thực thi.

<details>
<summary>Build từ mã nguồn</summary>

Cần Rust 1.89 trở lên và Node.js 22 trở lên. Giao diện web được biên dịch vào file thực thi.

```sh
git clone https://github.com/wik1ngst-1103/plan-atlas.git
cd plan-atlas
(cd web && npm ci && npm run build)
cargo build --release
# file thực thi: target/release/plan-atlas
```

</details>

## Bắt đầu

```sh
plan-atlas
```

Ở lần chạy đầu, Plan Atlas sẽ:

1. đề nghị kết nối với Claude Code (xem [Tích hợp Claude Code](#tích-hợp-claude-code)),
2. nhập các plan có sẵn trong `~/.claude/plans`,
3. mở giao diện tại `http://127.0.0.1:7420`.

Chạy lại lệnh khi Plan Atlas đang chạy sẽ mở thêm một tab trình duyệt thay vì khởi động phiên bản thứ hai.

## Sử dụng

### Các lệnh

| Lệnh | Mô tả |
|---|---|
| `plan-atlas` | Khởi động ứng dụng và mở trình duyệt. Tuỳ chọn: `--port <n>`, `--no-open`. |
| `plan-atlas setup [--yes]` | Kết nối Plan Atlas với Claude Code. |
| `plan-atlas uninstall-claude [--yes]` | Gỡ mọi thứ `setup` đã thêm; các cài đặt khác giữ nguyên. |
| `plan-atlas import [ĐƯỜNG_DẪN]... [--project <tên>]` | Nhập plan. Không có đường dẫn thì nhập từ `~/.claude/plans`. |
| `plan-atlas task start\|done <plan-id> <task-id>` | Cập nhật trạng thái việc từ dòng lệnh. |
| `plan-atlas task done <plan-id> <task-id> [--commit <sha>]... [--check "<lệnh>"]... [--note <ghi chú>]` | Hoàn thành việc kèm bằng chứng; in ra mức đạt được (`claimed`, `implemented`, `verified`). |
| `plan-atlas mcp` | Chạy MCP server qua stdio. Do Claude Code khởi động. |
| `plan-atlas hook` | Xử lý sự kiện hook của Claude Code. Do Claude Code gọi. |

### Nhập plan

Plan lưu ngoài `~/.claude/plans` có thể nhập từ giao diện hoặc dòng lệnh. Nhập lại một file không thay đổi sẽ không có tác dụng gì.

- **Giao diện:** chọn **Import plans** bên dưới danh sách dự án, chọn file Markdown hoặc một thư mục, chọn dự án đích rồi xác nhận.
- **Dòng lệnh:**

  ```sh
  plan-atlas import ~/notes/plans --project my-app
  ```

  Thư mục được quét đệ quy để tìm file `*.md`; bỏ qua thư mục ẩn, `node_modules` và `target`. Nếu không có `--project`, mỗi plan được gán vào Git repository chứa nó, sau đó là dự án của phiên Claude Code đã viết plan, cuối cùng là `unsorted`.

## Cài Plan Atlas thì nó làm gì

Cài file thực thi rồi chạy `plan-atlas setup` (được đề nghị ngay lần chạy đầu) sẽ thêm đúng ba thứ vào Claude Code, không làm gì khác:

| Thứ được thêm | Ở đâu | Dùng để làm gì |
|---|---|---|
| **10 Skill** | `~/.claude/skills/plan-atlas/` và `~/.claude/skills/atlas-*/` | `plan-atlas` là skill điều phối; chín skill `atlas-*` hướng dẫn từng bước của quy trình |
| **Hook, 6 sự kiện** | `~/.claude/settings.json` (sao lưu có dấu thời gian trước, hook sẵn có được giữ) | `PreToolUse`, `SubagentStart`, `SubagentStop`, `SessionEnd`: hiện trực tiếp Claude và từng trợ lý đang làm gì; `PostToolUse` và `PostToolUseFailure` (chỉ Bash): ghi lệnh chạy thành công hay thất bại, làm bằng chứng cho việc đang làm |
| **MCP server, 18 công cụ** | `claude mcp add --transport stdio --scope user plan-atlas -- plan-atlas mcp` | Cách duy nhất để Claude ghi plan, spec và ghi chú; Claude không tự ghi file vào `~/.plan-atlas` |

18 công cụ MCP:

- **Plan:** `list_plans`, `search_plans`, `get_plan`, `get_taxonomy`, `create_plan`, `update_plan`
- **Việc:** `start_task`, `complete_task`
- **Tính năng:** `create_feature`, `update_spec`, `set_track`, `get_feature`, `list_features`, `write_doc`, `write_checklist`, `record_converge`
- **Constitution:** `get_constitution`, `update_constitution`

### Quy trình được áp dụng

Quy trình chuyển thể từ [github/spec-kit](https://github.com/github/spec-kit) (phát triển theo spec: spec, plan, task, mã `US`/`FR`/`SC`/`CHK`, checklist kiểm tra chính văn bản yêu cầu) và cách hỏi đáp, kiểm chứng của [obra/superpowers](https://github.com/obra/superpowers). Các skill `atlas-*` dặn Claude giữ cách hỏi đáp của superpowers, nhưng lưu mọi spec, plan và tài liệu vào Plan Atlas thay vì vào repo của bạn.

```
specify ──► plan ──► tasks ──► implement ──► converge
   │         │                                  │  còn chỗ thiếu → việc mới ┐
 clarify   checklist  analyze   (tùy chọn)      └──────────── lặp lại ◄─────┘
```

Năm bước ở hàng trên là **đường tắt**, luôn dùng cho một tính năng. Ba bước còn lại là tùy chọn, bật theo dấu hiệu trong spec; Claude đề xuất kèm lý do, và bạn xác nhận trên web hoặc trong chat trước khi sang bước plan:

| Bước tùy chọn | Bật khi |
|---|---|
| clarify (làm rõ) | spec còn `[NEEDS CLARIFICATION]` hoặc phạm vi mơ hồ (hỏi tối đa 5 câu, từng câu một) |
| checklist | đụng tới bảo mật, API, giao diện, hiệu năng hoặc dữ liệu (mỗi lĩnh vực một checklist, như "unit test cho văn bản yêu cầu") |
| analyze (phân tích) | từ 2 user story trở lên, hơn khoảng 15 việc, hoặc dự án có constitution (báo cáo kiểm tra nhất quán, chỉ đọc) |

Mỗi dự án còn có thể có một **constitution** (nguyên tắc cốt lõi và quy định chung, làm một lần cho cả dự án) để quy trình đối chiếu. Nó là tùy chọn và không nằm trong luồng của từng tính năng.

**Converge (hội tụ)** đối chiếu phần đã làm với spec và plan. Mỗi chỗ thiếu thành một việc mới (các trường `converge`, `gap`, `covers`); implement và converge lặp lại đến khi một vòng không còn chỗ thiếu nào **và** mọi yêu cầu đều `verified` (xem dưới). Checklist là cổng trước implement: còn checklist chưa tick hết thì Claude dừng lại và hỏi bạn trước khi làm tiếp.

Bạn không phải chạy đủ chín bước. Việc nhỏ (sửa lỗi, đổi cấu hình, nâng thư viện, dọn mã) bỏ qua quy trình này và vẫn là **plan thường** tạo bằng `create_plan`, hiển thị như mọi plan khác. Khi chưa rõ, Claude sẽ hỏi bạn.

### Bằng chứng và độ phủ

Khi hoàn thành một việc, Claude có thể gửi kèm bằng chứng: các commit đã tạo và nguyên văn từng lệnh kiểm tra (test, lint, build) đã chạy. Plan Atlas kiểm phần kiểm được và gắn nhãn từng mục là **quan sát được** (Plan Atlas tự thấy: commit có trong repo, lệnh kiểm tra mà hook thấy chạy thành công kể từ lúc bắt đầu việc) hoặc **tự khai** (agent nêu, chưa kiểm được). Nếu lần chạy gần nhất quan sát được của một lệnh kiểm tra đã khai bị thất bại, lần hoàn thành bị từ chối và việc vẫn ở trạng thái đang làm. Kết quả được ghi nối vào một file cạnh plan, nên còn nguyên khi dựng lại chỉ mục.

Một việc đã xong đạt một trong ba mức: `verified` (thấy một lệnh kiểm tra đã khai chạy qua), `implemented` (có commit kiểm được hoặc thấy sửa file) hoặc `claimed` (không kiểm được gì). Mỗi yêu cầu (`FR-…`, `SC-…`) có trạng thái suy ra từ các việc cover nó; lấy dòng đầu tiên đúng:

| Trạng thái | Khi nào | Nghĩa là |
|---|---|---|
| `verified` | bạn đã xác nhận trên tab Độ phủ | một người đã xác nhận |
| `uncovered` | không việc nào cover | chưa ai định làm |
| `planned` | có việc cover chưa xong | đang làm |
| `claimed` | mọi việc cover đã xong, có việc chỉ ở mức `claimed` | agent nói xong, chưa có gì kiểm được |
| `implemented` | mọi việc cover đã xong, mức thấp nhất là `implemented` | có thay đổi thật, chưa thấy kiểm tra |
| `verified` | mọi việc cover đã xong và đều `verified` | có kiểm tra chạy qua trong lúc làm |

`claimed` là thứ các công cụ khác gọi là "xong". Tính năng chỉ thành `converged` khi một vòng converge không còn chỗ thiếu và mọi yêu cầu đều `verified`.

**Giới hạn.** `verified` nghĩa là "một lệnh kiểm tra do agent nêu đã chạy thành công trong lúc làm việc cover yêu cầu này". Nó không chứng minh phần mềm đúng, nên lệnh kiểm tra luôn hiện nguyên văn để bạn tự đánh giá (lệnh kết thúc bằng `|| true` luôn chạy qua). Ngoài ra:

- Lệnh có pipe (`cargo test | tail`) trả mã thoát của lệnh cuối, nên skill yêu cầu Claude chạy lệnh kiểm tra không pipe.
- Lệnh khớp theo đúng chuỗi: khai `cargo test` nhưng đã chạy `cargo test --lib` thì là `unobserved`. Lệnh chạy trước khi bắt đầu việc không được ghi.
- Một session chỉ gắn với một việc tại một thời điểm. Khi một session làm nhiều việc song song, lệnh được ghi cho việc bắt đầu sau cùng, và lệnh kiểm tra của các việc còn lại là `unobserved`. Sai lệch luôn theo hướng ghi thiếu, không bao giờ ghi nhận điều chưa xảy ra.

Agent khác dùng được qua MCP server hoặc các cờ của `plan-atlas task done`; không có hook thì bằng chứng dừng ở lệnh kiểm tra tự khai và commit kiểm được.

### Mọi thứ được lưu ở đâu

Chỉ trong `~/.plan-atlas`. Plan Atlas không ghi gì vào repo của dự án và không giữ bản sao nào ở đó. Nếu cần, bạn tự sao lưu `~/.plan-atlas`.

```
~/.plan-atlas/plans/<dự-án>/
  constitution.md                  tùy chọn, mỗi dự án một file
  2026-11-20-old-plan.md           plan thường, giữ nguyên
  003-product-reviews/             một tính năng: thư mục có spec.md
    spec.md                        user story, FR-001…, SC-001…, Clarifications
    plan.md                        plan duy nhất của tính năng, việc nằm bên trong
    research.md  data-model.md  quickstart.md  contracts/*.md
    checklists/<lĩnh-vực>.md       requirements.md, security.md, api.md, ui.md, ...
    analysis.md                    báo cáo của bước analyze
    docs/*.md                      ghi chú và báo cáo viết trong lúc làm việc
    evidence/confirmations.jsonl   các yêu cầu bạn đã xác nhận hoặc thu hồi trên web
    evidence/<plan-id>.jsonl       bằng chứng hoàn thành các việc trong plan của tính năng
  evidence/<plan-id>.jsonl         bằng chứng hoàn thành các việc của một plan thường
```

File Markdown vẫn là nguồn dữ liệu gốc; chỉ mục SQLite xoá đi dựng lại được. Plan bạn đang có giữ nguyên ID, đường dẫn và nội dung.

### Trên ứng dụng web

<p align="center">
  <img src="docs/images/feature-flow.png" alt="Tab Luồng của một tính năng: mỗi bước của quy trình một ô, kèm tài liệu bước đó sinh ra" width="900">
</p>

Trang tính năng có các tab **Luồng**, **Độ phủ**, **Đặc tả**, **Kế hoạch**, **Checklist** và **Tài liệu**. Tab Luồng là bản đồ của quy trình: tính năng đang ở bước nào, bước nào đã xong, bị bỏ qua hay đang chờ, tài liệu mỗi bước sinh ra (tài liệu viết trong lúc làm một việc được treo dưới việc đó), các vòng converge và số chỗ thiếu. Bấm một mã yêu cầu như `FR-003` để tô sáng các việc đáp ứng nó; yêu cầu chưa có việc nào sẽ được đánh dấu. Tab Độ phủ liệt kê mọi yêu cầu kèm trạng thái, các việc cover nó và bằng chứng của chúng (gắn nhãn quan sát được hoặc tự khai), lệnh kiểm tra hiện nguyên văn. Web chỉ có vài thao tác nhanh, ngoài ra không sửa được gì:

- tick mục checklist (ghi thẳng vào file),
- xác nhận hoặc thu hồi từng yêu cầu trên tab Độ phủ (cố ý không có nút "xác nhận tất cả"),
- xác nhận hoặc chỉnh các bước tùy chọn Claude đề xuất,
- đổi trạng thái việc.

Trả lời câu hỏi của bước clarify vẫn diễn ra trong cuộc trò chuyện ở Claude Code.

### Nguồn tham khảo

Quy trình, tên các bước, mã `US`/`FR`/`SC`/`CHK` và ý tưởng checklist lấy từ [github/spec-kit](https://github.com/github/spec-kit); nếp làm việc brainstorm, spec, plan, thực hiện, kiểm chứng lấy từ [obra/superpowers](https://github.com/obra/superpowers). Cả hai đều theo giấy phép MIT và các skill đều ghi rõ nguồn tham khảo. Cảm ơn cả hai dự án.

## Tích hợp Claude Code

`plan-atlas setup` thực hiện ba thay đổi trong cấu hình Claude Code:

| Thay đổi | Vị trí |
|---|---|
| Cài 10 Skill: `plan-atlas` chỉ cho Claude ghi plan và spec ở đâu, theo cấu trúc nào; chín skill `atlas-*` hướng dẫn các bước của quy trình | `~/.claude/skills/plan-atlas/`, `~/.claude/skills/atlas-*/` |
| Thêm hook cho `PreToolUse`, `SubagentStart`, `SubagentStop`, `SessionEnd`, và cho `PostToolUse`, `PostToolUseFailure` với matcher `Bash` | `~/.claude/settings.json` (sao lưu kèm thời gian trước khi ghi; giữ nguyên hook sẵn có) |
| Đăng ký MCP server | `claude mcp add --transport stdio --scope user plan-atlas -- plan-atlas mcp` |

Khi đã tích hợp, Claude tạo plan qua MCP server, ghi nhận tiến độ từng việc và liên kết các plan liên quan. Plan viết trong plan mode của Claude Code được đăng ký sau khi bạn duyệt. Để hoàn tác toàn bộ, chạy `plan-atlas uninstall-claude`.

**Nâng cấp:** nếu các Skill đã được cài, chạy phiên bản `plan-atlas` mới sẽ tự cập nhật chúng, và thêm các sự kiện hook mà phiên bản mới cần (sao lưu `settings.json` trước khi ghi). Chạy lại `plan-atlas setup` nếu thiếu skill.

## Cấu hình

| Thiết lập | Mặc định | Thay đổi bằng |
|---|---|---|
| Thư mục dữ liệu | `~/.plan-atlas` | Biến môi trường `PLAN_ATLAS_HOME` |
| Cổng | `7420`, tự lùi tới `7430` | `--port` hoặc `PLAN_ATLAS_PORT` |
| Thư mục Claude Code | `~/.claude` | `CLAUDE_CONFIG_DIR` |
| Ngôn ngữ giao diện | Theo trình duyệt (tiếng Anh hoặc tiếng Việt) | Nút đổi ngôn ngữ trên thanh trên cùng |
| Bộ phân loại chủ đề | `~/.plan-atlas/taxonomy.toml` | Sửa file rồi chạy `plan-atlas setup` để cập nhật Skill |

## Định dạng plan

Plan là file Markdown có phần front matter YAML. Claude tạo plan qua MCP server nên hiếm khi cần viết tay. Vẫn có thể sửa tay: file được lập chỉ mục lại khi lưu, lỗi cấu trúc hiển thị thành cảnh báo trong giao diện thay vì làm hỏng ứng dụng.

<details>
<summary>Ví dụ</summary>

```markdown
---
id: PLAN-auth-gateway-001
project: auth-gateway
title: Migrate sessions to JWT + RBAC
tags: [type/feature, domain/security, tech/jwt]
related:
  - { to: PLAN-auth-gateway-000, type: depends_on }
created: 2026-11-20
---
## 01. Overview
## 02. Requirements & Scope
## 03. Technical Analysis
### Current Architecture
### Existing Problems
### Proposed Architecture
## 04. Task Breakdown
### TASK-001: Authentication Service
- complexity: 4
- model: opus
- effort: medium
- status: todo
- tags: [tech/jwt]

Mô tả và tiêu chí hoàn thành.
## 05. Risks & Rollback
```

Loại quan hệ hỗ trợ: `depends_on`, `extends`, `relates_to`. Trạng thái việc: `todo`, `in_progress`, `review`, `done`.

File `plan.md` của một tính năng dùng cùng định dạng, thêm vài trường tùy chọn cho việc do quy trình ghi:

```markdown
### TASK-011: Limit comment length
- story: US1
- covers: [FR-002, SC-001]
- converge: 1
- gap: partial
```

`story` gắn việc với một user story, `covers` liệt kê mã yêu cầu và tiêu chí thành công mà việc đáp ứng, còn `converge` (số vòng) và `gap` (`missing`, `partial`, `contradicts` hoặc `unrequested`) đánh dấu việc do một vòng converge sinh ra.

</details>

## Kiến trúc

```
Claude Code ── MCP (stdio) ── plan-atlas mcp ──┐
Claude Code ── hooks ──────── plan-atlas hook ─┼──► chỉ mục SQLite ◄── plan-atlas server (127.0.0.1)
~/.plan-atlas/plans/**/*.md ◄ theo dõi file ──┘                              ▲
                                                                          trình duyệt
```

- Một file thực thi Rust đảm nhận web server, MCP server, xử lý hook và trình cài đặt. Giao diện Svelte được nhúng sẵn bên trong.
- File Markdown là nguồn dữ liệu gốc. Cơ sở dữ liệu SQLite chỉ là chỉ mục, có thể xoá và dựng lại bất cứ lúc nào.
- Cập nhật trực tiếp được đẩy tới trình duyệt qua Server-Sent Events.
- Một tính năng là một thư mục (`NNN-ten/`) có `spec.md`; `plan.md` của nó được lập chỉ mục như plan thường, còn các file Markdown khác (checklist, tài liệu) có bộ đọc riêng. Trạng thái từng bước trên bản đồ luồng được suy ra từ các file, không lưu riêng.

## Bảo mật và quyền riêng tư

- Không thu thập dữ liệu sử dụng. Server chỉ lắng nghe ở `127.0.0.1` và không kết nối ra ngoài.
- Request bị từ chối nếu header `Host` không phải server cục bộ, giúp chống DNS rebinding. Request ghi dữ liệu còn phải có header riêng.
- Nội dung plan được làm sạch trước khi hiển thị.
- Với lệnh Bash, hook chỉ lưu lệnh chạy thành công hay không và mã băm của lệnh, không bao giờ lưu nguyên văn lệnh hay output, vì lệnh có thể chứa token.
- Bộ xử lý hook được thiết kế để không bao giờ ảnh hưởng Claude Code: luôn thoát với mã 0, không in ra gì và kết thúc trong 200 ms.

Để báo lỗ hổng bảo mật, xem [SECURITY.md](SECURITY.md).

## Đóng góp

Hoan nghênh mọi đóng góp: mã nguồn, bản dịch, chủ đề cho bộ phân loại, tài liệu và báo lỗi. Xem [CONTRIBUTING.md](CONTRIBUTING.md) để biết cách thiết lập môi trường và quy ước. Mọi người tham gia cần tuân thủ [Quy tắc ứng xử](CODE_OF_CONDUCT.md). Issue và pull request viết bằng tiếng Việt cũng được chấp nhận.

## Lộ trình

- Chạy nền như dịch vụ hệ điều hành (launchd, systemd, Windows service)
- Chi phí và lượng token theo từng việc
- Xuất plan thành trang tĩnh để chia sẻ
- Thêm ngôn ngữ giao diện

## Giấy phép

Phát hành theo [giấy phép MIT](LICENSE).
