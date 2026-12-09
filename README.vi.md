<div align="center">

# Plan Atlas

**Mọi việc agent làm đều truy được về một yêu cầu trong spec, và có bằng chứng.**

[![CI](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml/badge.svg)](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/plan-atlas)](https://www.npmjs.com/package/plan-atlas)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey)
[![Website](https://img.shields.io/badge/website-wik1ngst--1103.github.io%2Fplan--atlas-3b5bdb)](https://wik1ngst-1103.github.io/plan-atlas/)

[English](README.md) · **Tiếng Việt**

</div>

<p align="center">
  <img src="docs/images/overview.vi.png" alt="Trang tổng quan của Plan Atlas: thanh bên có ô chuyển dự án, bảng dự án, tính năng và plan, cùng khung hoạt động trực tiếp cho thấy Claude và hai trợ lý đang làm việc" width="900">
</p>

Plan Atlas giữ spec, plan và bằng chứng đằng sau công việc Claude Code làm trong các dự án của bạn, và buộc công việc đó theo hai nguyên tắc:

- **Mọi việc bắt đầu từ một spec đã chốt.** Một tính năng, một lần sửa lỗi, một lần nâng thư viện: việc nào cũng bắt đầu từ một spec bạn đã đồng ý; plan, việc, bản sửa lỗi và các session sau đều truy được về các yêu cầu trong spec đó.
- **Xong hay chưa là do bằng chứng, không do lời agent.** Mỗi yêu cầu có trạng thái suy ra từ bằng chứng (commit có thật, lệnh kiểm tra thấy chạy qua, xác nhận của chính bạn), không từ lời agent nói đã xong.

Trong lúc Claude làm việc, Plan Atlas cho biết việc nào đang được thực hiện và từng trợ lý (subagent) đang làm gì, bằng ngôn ngữ dễ hiểu cả với người không chuyên kỹ thuật. Khi một session dừng giữa chừng, session sau hỏi Plan Atlas việc đang ở đâu thay vì dựa vào trí nhớ. Toàn bộ chạy trên máy của bạn, từ một file thực thi duy nhất.

### Video

<p align="center">
  <a href="https://wik1ngst-1103.github.io/plan-atlas/#film"><img src="docs/images/intro-preview.vi.gif" alt="Video giới thiệu: một yêu cầu đi từ chỉ khai, không bằng chứng, tới đã xác minh, trên màn hình thật của Plan Atlas. Bấm để xem." width="900"></a>
</p>

<p align="center"><sub>Giới thiệu, 43 giây, không có tiếng. <a href="https://wik1ngst-1103.github.io/plan-atlas/#film">Xem trên trang web</a> hoặc tải <a href="site/assets/video/plan-atlas-intro-vi.mp4">file MP4</a>.</sub></p>

<p align="center">
  <a href="https://wik1ngst-1103.github.io/plan-atlas/#how-it-works"><img src="docs/images/workflow-video-poster.vi.png" alt="Video thuyết minh: quy trình Plan Atlas áp dụng và kiến trúc phía sau. Bấm để xem." width="900"></a>
</p>

<p align="center"><sub>Cách hoạt động, có thuyết minh, 2 phút 17 giây: quy trình và kiến trúc phía sau. <a href="https://wik1ngst-1103.github.io/plan-atlas/#how-it-works">Xem trên trang web</a>, hoặc tải file MP4 bản <a href="site/assets/video/plan-atlas-workflow-vi.mp4">tiếng Việt</a> hay <a href="site/assets/video/plan-atlas-workflow-en.mp4">tiếng Anh</a>.</sub></p>

## Mục lục

- [Tính năng](#tính-năng)
- [Cài đặt](#cài-đặt)
- [Bắt đầu](#bắt-đầu)
- [Sử dụng](#sử-dụng)
- [Cài Plan Atlas thì nó làm gì](#cài-plan-atlas-thì-nó-làm-gì)
- [Tích hợp Claude Code](#tích-hợp-claude-code)
- [Cấu hình](#cấu-hình)
- [Định dạng plan](#định-dạng-plan)
- [Benchmark](#benchmark)
- [Kiến trúc](#kiến-trúc)
- [Bảo mật và quyền riêng tư](#bảo-mật-và-quyền-riêng-tư)
- [Đóng góp](#đóng-góp)
- [Giấy phép](#giấy-phép)

## Tính năng

- **Kho plan tập trung.** Plan của mọi dự án nằm ở một nơi, phân nhóm theo dự án. Plan có sẵn trong `~/.claude/plans` được nhập tự động; plan lưu ở nơi khác có thể nhập theo file hoặc thư mục. File gốc không bao giờ bị sửa.
- **Mọi việc bắt đầu từ spec.** Tính năng mới đi theo đặc tả, lập kế hoạch, chia việc, thực hiện và hội tụ, kèm các bước tùy chọn làm rõ, checklist, phân tích. Bug ở một yêu cầu đã có thành plan sửa lỗi trỏ tới yêu cầu đó; việc nhỏ hơn có spec nhỏ vài dòng, tạo bằng một lời gọi cùng plan một việc. Plan mới không gắn spec nào bị từ chối. Spec, plan, checklist và ghi chú viết trong lúc làm việc được lưu chung. Xem [Quy trình được áp dụng](#quy-trình-được-áp-dụng).
- **Độ phủ dựa trên bằng chứng.** Claude hoàn thành một việc kèm các commit đã tạo và nguyên văn các lệnh kiểm tra đã chạy. Plan Atlas tra commit trong git, đối chiếu từng lệnh kiểm tra với kết quả lệnh mà hook đã thấy, rồi gắn nhãn từng bằng chứng là quan sát được hoặc tự khai. Tab Độ phủ hiện mỗi yêu cầu là chưa có task, đang làm, chỉ khai, đã thay đổi hoặc đã xác minh, và bạn có thể tự xác nhận từng yêu cầu. Tính năng chỉ hội tụ khi mọi yêu cầu đã xác minh. Xem [Bằng chứng và độ phủ](#bằng-chứng-và-độ-phủ).
- **Bug mở lại đúng yêu cầu nó làm hỏng.** Khi có plan sửa lỗi đang mở, yêu cầu được sửa tính là đang làm, kể cả khi trước đó đã xác minh hoặc được xác nhận tay, và chỉ trở lại đã xác minh khi plan sửa lỗi đã xong: nhờ bằng chứng, gồm cả bằng chứng của bản sửa, hoặc nhờ xác nhận của bạn.
- **Nhật ký thay đổi spec.** Khi tính năng đã có plan, đổi spec phải kèm lý do. Mỗi lần đổi được ghi lại cùng các yêu cầu được thêm, bỏ hoặc đổi, và bằng chứng cũ hơn lần đổi gần nhất của một yêu cầu không còn được tính cho yêu cầu đó.
- **Làm tiếp từ chỗ session trước dừng.** `resume` (công cụ MCP, lệnh dòng lệnh và dải trên trang tính năng) suy ra từ file và bằng chứng việc nào đang mở, việc nào làm tiếp và điều gì cần kiểm lại: việc chỉ có lời khai, commit đã ghi nay không còn, spec đổi sau lần làm gần nhất.
- **Bản đồ luồng của tính năng.** Mỗi tính năng có tab Luồng cho thấy bước hiện tại, tài liệu mỗi bước sinh ra và các vòng hội tụ. Tick checklist và xác nhận các bước được đề xuất ngay trên web.
- **Plan dạng tài liệu.** Cấu trúc thống nhất (Tổng quan, Yêu cầu & phạm vi, Phân tích kỹ thuật, Chia nhỏ công việc, Rủi ro & phương án lùi), kèm mục lục theo sát vị trí đang đọc.
- **Theo dõi công việc.** Mỗi việc có trạng thái, độ khó từ 1 đến 5, model và mức suy nghĩ được khuyến nghị. Cập nhật bằng kéo thả trên bảng công việc.
- **Sơ đồ luồng.** Mỗi plan có tab Luồng cho thấy việc nào phụ thuộc việc nào, việc nào chạy song song được và chuỗi dài nhất. Sơ đồ vừa với bề ngang trang: vẽ từ trái sang phải khi đủ chỗ, không thì từ trên xuống, không cần cuộn ngang.
- **Không gian làm việc theo dự án.** Chọn một dự án ở ô chuyển dự án trên thanh bên, mọi màn hình (tổng quan, tính năng, plan, bảng công việc, bản đồ) đều là của dự án đó; *Tất cả dự án* gom lại toàn bộ. Dự án, tính năng và plan hiển thị dạng bảng nên hàng trăm plan vẫn dễ đọc. Bảng plan mở với plan mới nhất ở trên và sắp xếp được theo tên, trạng thái hoặc tiến độ; trình duyệt nhớ lựa chọn của bạn.
- **Hoạt động trực tiếp.** Một khung bên cạnh trang cho biết Claude đang làm việc nào và từng trợ lý đang làm gì, xếp theo dự án và plan, trong lúc bạn vẫn đọc tiếp. Lệnh gốc có thể xem khi cần.
- **Bản đồ kiến thức.** Chủ đề lấy từ một bộ phân loại dùng chung, có thể chỉnh sửa. *Theo chủ đề* hiện mỗi chủ đề một thẻ kèm các plan và tiến độ; *Chuỗi plan liên kết* chỉ vẽ các plan có khai báo `depends_on`, `extends` hoặc `relates_to`, thành từng chuỗi phụ thuộc nhỏ.
- **Tìm kiếm.** Tìm toàn văn trong plan, việc và chủ đề, không phân biệt dấu tiếng Việt.
- **Giao diện song ngữ.** Tiếng Anh và tiếng Việt, tự chọn theo ngôn ngữ trình duyệt và đổi được ở cuối thanh bên. Mặc định giao diện tối; giao diện sáng theo cài đặt của hệ điều hành.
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
| `plan-atlas resume [ID] [--project <tên>] [--json]` | Cho biết việc đang mở đến đâu và làm gì tiếp, dạng văn bản hoặc JSON. Không có `ID` thì liệt kê việc đang mở của dự án. Dành cho agent không có skill của Plan Atlas. |
| `plan-atlas mcp` | Chạy MCP server qua stdio. Do Claude Code khởi động. |
| `plan-atlas hook` | Xử lý sự kiện hook của Claude Code. Do Claude Code gọi. |

### Nhập plan

Plan lưu ngoài `~/.claude/plans` có thể nhập từ giao diện hoặc dòng lệnh. Nhập lại một file không thay đổi sẽ không có tác dụng gì.

- **Giao diện:** chọn **Nhập plan** ở cuối thanh bên, chọn file Markdown hoặc một thư mục, chọn dự án đích rồi xác nhận.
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
| **MCP server, 21 công cụ** | `claude mcp add --transport stdio --scope user plan-atlas -- plan-atlas mcp` | Cách duy nhất để Claude ghi plan, spec và ghi chú; Claude không tự ghi file vào `~/.plan-atlas` |

21 công cụ MCP:

- **Plan:** `list_plans`, `search_plans`, `get_plan`, `get_taxonomy`, `create_plan`, `update_plan`
- **Việc:** `start_task`, `complete_task`
- **Tính năng:** `create_feature`, `update_spec`, `set_track`, `get_feature`, `get_requirements`, `get_doc`, `list_features`, `write_doc`, `write_checklist`, `record_converge`
- **Constitution:** `get_constitution`, `update_constitution`
- **Làm tiếp:** `resume`

### Quy trình được áp dụng

Quy trình chuyển thể từ [github/spec-kit](https://github.com/github/spec-kit) (phát triển theo spec: spec, plan, task, mã `US`/`FR`/`SC`/`CHK`, checklist kiểm tra chính văn bản yêu cầu) và cách hỏi đáp, kiểm chứng của [obra/superpowers](https://github.com/obra/superpowers). Các skill `atlas-*` dặn Claude giữ cách hỏi đáp của superpowers, nhưng lưu mọi spec, plan và tài liệu vào Plan Atlas thay vì vào repo của bạn.

Mọi việc bắt đầu từ một spec, theo một trong ba đường. Trước khi tạo gì, Claude tìm yêu cầu khớp với việc (`list_features`, `search_plans`), nói với bạn đường nó đề xuất ("việc này khớp `FEAT-shop-003/FR-002`" hoặc "không khớp yêu cầu nào, tôi viết spec nhỏ") và chờ bạn đồng ý:

| Việc | Đường | Tạo bằng |
|---|---|---|
| Hành vi mới người dùng thấy được, hoặc việc nhiều bước | **Tính năng**: quy trình đầy đủ bên dưới | `create_feature`, sau đó `create_plan` kèm `feature_id` |
| Sửa một hành vi lệch khỏi yêu cầu đã có trong một spec | **Plan sửa lỗi** | `create_plan` kèm `fixes: ["FEAT-shop-003/FR-002"]` |
| Còn lại: bug ở chỗ chưa có yêu cầu, cấu hình, nâng thư viện, dọn mã | **Spec nhỏ** | `create_feature` kèm `kind: "small"` |

`create_plan` không có `feature_id` cũng không có `fixes` bị từ chối, kể cả plan từ plan mode của Claude Code: sau khi bạn duyệt, Claude chọn đường rồi mới đăng ký. Plan nhập từ file giữ nguyên, mang nhãn *Chưa gắn spec*.

Một tính năng đi qua các bước sau:

<p align="center"><img src="docs/images/workflow.vi.png" alt="Quy trình một tính năng: specify, plan, tasks, implement và converge luôn chạy; clarify, checklist và analyze chỉ chạy khi spec cần; converge đưa mỗi chỗ thiếu về implement thành việc mới cho tới khi hết và mọi yêu cầu đều đã xác minh." width="900"></p>

Năm bước ở hàng trên là **đường tắt**, luôn dùng cho một tính năng. Ba bước còn lại là tùy chọn, bật theo dấu hiệu trong spec; Claude đề xuất kèm lý do, và bạn xác nhận trên web hoặc trong chat trước khi sang bước plan:

| Bước tùy chọn | Bật khi |
|---|---|
| clarify (làm rõ) | spec còn `[NEEDS CLARIFICATION]` hoặc phạm vi mơ hồ (hỏi tối đa 5 câu, từng câu một) |
| checklist | đụng tới bảo mật, API, giao diện, hiệu năng hoặc dữ liệu (mỗi lĩnh vực một checklist, như "unit test cho văn bản yêu cầu") |
| analyze (phân tích) | từ 2 user story trở lên, hơn khoảng 15 việc, hoặc dự án có constitution (báo cáo kiểm tra nhất quán, chỉ đọc) |

Mỗi dự án còn có thể có một **constitution** (nguyên tắc cốt lõi và quy định chung, làm một lần cho cả dự án) để quy trình đối chiếu. Nó là tùy chọn và không nằm trong luồng của từng tính năng.

**Converge (hội tụ)** đối chiếu phần đã làm với spec và plan. Mỗi chỗ thiếu thành một việc mới (các trường `converge`, `gap`, `covers`); implement và converge lặp lại đến khi một vòng không còn chỗ thiếu nào **và** mọi yêu cầu đều `verified` (xem dưới). Checklist là cổng trước implement: còn checklist chưa tick hết thì Claude dừng lại và hỏi bạn trước khi làm tiếp.

**Spec nhỏ.** Spec nhỏ gồm một đoạn mô tả vấn đề, một đến ba yêu cầu và danh sách *Out of scope* (không làm). Claude trình spec nhỏ cho bạn trong cuộc trò chuyện; khi bạn đồng ý, việc chỉ cần bốn lời gọi: `create_feature` kèm `kind: "small"` (spec được ghi ở trạng thái đang làm, các bước tùy chọn được bỏ qua, và một plan một việc cover mọi yêu cầu được tạo luôn), `start_task`, `complete_task` kèm bằng chứng, và `record_converge`. Spec nhỏ có hơn 3 yêu cầu hoặc hơn 5 việc sẽ có cảnh báo gợi ý chuyển thành tính năng đầy đủ.

**Bug.** Khi một bug làm hỏng một yêu cầu đã có, Claude mở plan sửa lỗi ghi rõ yêu cầu đó (`fixes`). Yêu cầu tụt về `planned` (xác nhận tay bị thu hồi, tính năng đã hội tụ quay lại đang làm) và giữ nguyên như vậy khi plan sửa lỗi còn mở; trong thời gian đó không xác nhận tay được. Khi plan sửa lỗi xong, các việc của nó được tính cho yêu cầu nó sửa, cùng với các việc vốn đã cover yêu cầu đó, nên yêu cầu trở lại `verified` khi tất cả đều đạt (hoặc khi bạn xác nhận), rồi Claude chạy converge lại cho tính năng:

<p align="center"><img src="docs/images/bug-fix.vi.svg" alt="Sửa một bug làm hỏng yêu cầu: yêu cầu đã xác minh tụt về planned khi plan sửa lỗi ghi tên nó được mở, trở lại verified khi các việc sửa xong kèm bằng chứng, rồi tính năng chạy converge lại." width="900"></p>

**Đổi spec.** Khi tính năng chưa có plan, spec đổi thoải mái. Từ lúc có plan, `update_spec` phải kèm `reason` (lý do). Mỗi lần đổi được ghi vào spec (thời điểm, lý do, các yêu cầu được thêm, bỏ hoặc đổi); yêu cầu bị đổi hoặc bỏ mất xác nhận tay, và bằng chứng ghi trước lần đổi gần nhất của một yêu cầu không còn được tính cho yêu cầu đó.

**Làm tiếp qua nhiều session.** Khi bạn nói "làm tiếp" ở một session mới, Claude gọi `resume` trước mọi việc khác. Nó liệt kê việc đang mở (plan sửa lỗi đang mở, và tính năng, spec nhỏ chưa hội tụ, việc có hoạt động gần nhất đứng đầu) và, với việc bạn chọn, cho biết vị trí (`Nhóm 3/5 · TASK-015 · 14/32 task`), các việc đang làm, các việc tiếp theo đã đủ điều kiện, các việc xong gần nhất kèm mức bằng chứng, và phần cần kiểm lại: việc đã xong nhưng chỉ có lời khai (`claimed`), commit từng ghi là có thật nay không còn trong repo, các yêu cầu chưa xác minh và các lần đổi spec sau lần làm gần nhất. Mọi thứ trong đó lấy từ file, bằng chứng và repo git. Việc dừng giữa chừng có thể để lại ghi chú bàn giao (`docs/handoff-<task>.md`); `resume` chỉ trả về đường dẫn của nó, đánh dấu rõ đây là ghi chú của agent, không phải sự thật đã kiểm.

### Bằng chứng và độ phủ

Khi hoàn thành một việc, Claude có thể gửi kèm bằng chứng: các commit đã tạo và nguyên văn từng lệnh kiểm tra (test, lint, build) đã chạy. Plan Atlas kiểm phần kiểm được và gắn nhãn từng mục là **quan sát được** (Plan Atlas tự thấy: commit có trong repo, lệnh kiểm tra mà hook thấy chạy thành công kể từ lúc bắt đầu việc) hoặc **tự khai** (agent nêu, chưa kiểm được). Nếu lần chạy gần nhất quan sát được của một lệnh kiểm tra đã khai bị thất bại, lần hoàn thành bị từ chối và việc vẫn ở trạng thái đang làm. Kết quả được ghi nối vào một file cạnh plan, nên còn nguyên khi dựng lại chỉ mục.

Một việc đã xong đạt một trong ba mức: `verified` (thấy một lệnh kiểm tra đã khai chạy qua), `implemented` (có commit kiểm được hoặc thấy sửa file) hoặc `claimed` (không kiểm được gì). Mỗi yêu cầu (`FR-…`, `SC-…`) có trạng thái suy ra từ các việc cover nó; lấy dòng đầu tiên đúng:

| Trạng thái | Khi nào | Nghĩa là |
|---|---|---|
| `planned` | có plan sửa lỗi đang mở cho nó | đang được sửa, bất kể trước đó ở trạng thái nào |
| `verified` | bạn đã xác nhận trên tab Độ phủ | một người đã xác nhận |
| `uncovered` | không việc nào cover | chưa ai định làm |
| `planned` | có việc cover chưa xong | đang làm |
| `claimed` | mọi việc cover đã xong, có việc chỉ ở mức `claimed` | agent nói xong, chưa có gì kiểm được |
| `implemented` | mọi việc cover đã xong, mức thấp nhất là `implemented` | có thay đổi thật, chưa thấy kiểm tra |
| `verified` | mọi việc cover đã xong và đều `verified` | có kiểm tra chạy qua trong lúc làm |

Lần hoàn thành ghi trước lần đổi nội dung gần nhất của một yêu cầu không được tính cho yêu cầu đó: việc chỉ ở mức `claimed` với yêu cầu này cho đến khi được hoàn thành lại. Các việc của plan sửa lỗi được tính cho các yêu cầu nó sửa.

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
  2026-11-20-old-plan.md           plan nhập từ file, chưa gắn spec, giữ nguyên
  2026-12-04-fix-review-limit.md   plan sửa lỗi: `fixes: [FEAT-…/FR-…]` trong front matter
  003-product-reviews/             một tính năng: thư mục có spec.md
    spec.md                        user story, FR-001…, SC-001…, Clarifications, nhật ký thay đổi
    plan.md                        plan duy nhất của tính năng, việc nằm bên trong
    research.md  data-model.md  quickstart.md  contracts/*.md
    checklists/<lĩnh-vực>.md       requirements.md, security.md, api.md, ui.md, ...
    analysis.md                    báo cáo của bước analyze
    docs/*.md                      ghi chú và báo cáo viết trong lúc làm việc, ghi chú bàn giao
    evidence/confirmations.jsonl   các yêu cầu bạn đã xác nhận hoặc thu hồi trên web
    evidence/<plan-id>.jsonl       bằng chứng hoàn thành các việc trong plan của tính năng
  014-bump-axum/                   một spec nhỏ: spec.md (`kind: small`) và plan.md một việc
  evidence/<plan-id>.jsonl         bằng chứng hoàn thành các việc của plan sửa lỗi hoặc plan nhập
```

File Markdown vẫn là nguồn dữ liệu gốc; chỉ mục SQLite xoá đi dựng lại được. Plan bạn đang có giữ nguyên ID, đường dẫn và nội dung.

### Trên ứng dụng web

Thanh bên chứa ô chuyển dự án và các màn hình của dự án đang chọn: **Tổng quan** (việc đang mở, tính năng, plan), **Tính năng**, **Plan**, **Bảng công việc** và **Bản đồ kiến thức**. Thanh trên cùng có đường dẫn, ô tìm kiếm (`/`) và nút bật khung hoạt động trực tiếp; khung này nằm cạnh trang trên màn hình từ 1280 px trở lên và mở dạng ngăn kéo trên màn hình nhỏ hơn. Trang nào cũng mở đầu bằng cùng một phần đầu: tiêu đề, một dòng thông tin, rồi các tab.

<p align="center">
  <img src="docs/images/feature-flow.vi.png" alt="Tab Luồng của một tính năng: mỗi bước của quy trình một ô kèm tài liệu bước đó sinh ra, và bước xác nhận lộ trình" width="900">
</p>

Trang tính năng có các tab **Luồng**, **Độ phủ**, **Đặc tả**, **Kế hoạch**, **Checklist** và **Tài liệu**. Tab Luồng là bản đồ của quy trình: tính năng đang ở bước nào, bước nào đã xong, bị bỏ qua hay đang chờ, tài liệu mỗi bước sinh ra (tài liệu viết trong lúc làm một việc được treo dưới việc đó), các vòng converge và số chỗ thiếu. Bấm một mã yêu cầu như `FR-003` để tô sáng các việc đáp ứng nó; yêu cầu chưa có việc nào sẽ được đánh dấu. Tab Độ phủ liệt kê mọi yêu cầu kèm trạng thái, các việc cover nó và bằng chứng của chúng (gắn nhãn quan sát được hoặc tự khai), lệnh kiểm tra hiện nguyên văn. Mỗi yêu cầu còn liệt kê các plan sửa lỗi trỏ tới nó (ghi *đang sửa lỗi* khi còn mở) và ngày nội dung của nó đổi gần nhất; tab Đặc tả liệt kê các thay đổi sau khi spec được chốt.

Tính năng chưa hội tụ có dải **Làm tiếp** bên dưới các tab: dòng vị trí, những gì cần kiểm lại, plan sửa lỗi cần làm trước, và nút **Sao chép câu lệnh** chép một câu như `Làm tiếp FEAT-shop-003 trong Plan Atlas` để dán vào agent. Trang dự án có các tab **Tổng quan**, **Plan** và **Tính năng**. *Tổng quan* là tình hình dự án: số plan và số việc, các việc đang mở (**Đang làm dở**), năm plan mới nhất và các chủ đề dự án đang làm, mỗi chủ đề mở ra trên bản đồ kiến thức. *Plan* liệt kê toàn bộ plan, có ô tìm kiếm, lọc theo trạng thái và plan chưa gắn spec, và sắp xếp; plan chưa gắn spec được tách riêng. Trang của plan sửa lỗi ghi rõ các yêu cầu nó sửa, liên kết tới chúng trên tab Độ phủ của tính năng, và spec nhỏ mang nhãn *Spec nhỏ*.

<p align="center">
  <img src="docs/images/project-plans.vi.png" alt="Tab Plan của một dự án: ô tìm kiếm, bộ lọc trạng thái và menu sắp xếp phía trên bảng plan, mới nhất trước, kèm trạng thái, tiến độ và chủ đề" width="900">
</p>

<p align="center">
  <img src="docs/images/coverage.vi.png" alt="Tab Độ phủ: mỗi yêu cầu kèm trạng thái, các việc cover nó, bằng chứng và nút Xác nhận" width="900">
</p>

Tab **Luồng** của plan vẽ các việc theo từng đợt: việc cùng đợt chạy song song được, màu nhấn đánh dấu chuỗi dài nhất (critical path). Sơ đồ vẽ từ trái sang phải khi các đợt vừa bề ngang, không thì từ trên xuống, và đợt nào quá rộng thì chia thành nhiều dòng; có nút chọn hướng **Ngang** hoặc **Dọc**. **Bản đồ kiến thức** có hai kiểu xem cho dự án đang chọn: *Theo chủ đề*, mỗi chủ đề một thẻ kèm các plan (mới nhất trước) và tiến độ, và *Chuỗi plan liên kết*, các chuỗi plan có khai báo liên kết với nhau. Plan không có liên kết chỉ được đếm, không vẽ.

<p align="center">
  <img src="docs/images/plan-flow.vi.png" alt="Tab Luồng của một plan: mười việc vẽ thành năm đợt từ trên xuống, đường nối giữa các việc phụ thuộc nhau, chuỗi dài nhất tô màu nhấn" width="900">
</p>

<p align="center">
  <img src="docs/images/map.vi.png" alt="Bản đồ kiến thức theo chủ đề: mỗi chủ đề một thẻ kèm các plan, mới nhất trước, và thanh tiến độ việc đã xong" width="900">
</p>

<p align="center">
  <img src="docs/images/plan-document.vi.png" alt="Một plan đọc dạng tài liệu: dòng thông tin, chủ đề, plan nó phụ thuộc, các mục đánh số và mục lục theo vị trí đang đọc" width="900">
</p>

Web chỉ có vài thao tác nhanh, ngoài ra không sửa được gì:

- tick mục checklist (ghi thẳng vào file),
- xác nhận hoặc thu hồi từng yêu cầu trên tab Độ phủ (cố ý không có nút "xác nhận tất cả", và không xác nhận được khi yêu cầu còn plan sửa lỗi đang mở),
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

Khi đã tích hợp, Claude tạo plan qua MCP server, ghi nhận tiến độ từng việc và liên kết các plan liên quan. Plan viết trong plan mode của Claude Code được đăng ký sau khi bạn duyệt, theo một trong ba đường. Để hoàn tác toàn bộ, chạy `plan-atlas uninstall-claude`.

**Nâng cấp:** nếu các Skill đã được cài, chạy phiên bản `plan-atlas` mới sẽ tự cập nhật chúng, và thêm các sự kiện hook mà phiên bản mới cần (sao lưu `settings.json` trước khi ghi). Chạy lại `plan-atlas setup` nếu thiếu skill.

## Cấu hình

| Thiết lập | Mặc định | Thay đổi bằng |
|---|---|---|
| Thư mục dữ liệu | `~/.plan-atlas` | Biến môi trường `PLAN_ATLAS_HOME` |
| Cổng | `7420`, tự lùi tới `7430` | `--port` hoặc `PLAN_ATLAS_PORT` |
| Thư mục Claude Code | `~/.claude` | `CLAUDE_CONFIG_DIR` |
| Ngôn ngữ giao diện | Theo trình duyệt (tiếng Anh hoặc tiếng Việt) | Nút EN / VI ở cuối thanh bên |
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

Plan sửa lỗi là một plan nằm phẳng trong thư mục dự án, có `fixes` trong front matter. Server ghi trường này và `update_plan` giữ nguyên nó:

```markdown
---
id: PLAN-shop-021
project: shop
title: Fix the review length limit
fixes: [FEAT-shop-003/FR-002]
---
```

Front matter của spec cũng do server quản lý. Cạnh `id`, `status` và `track`, nó có `kind: small` với spec nhỏ (không có `kind` nghĩa là tính năng đầy đủ) và, khi spec đã chốt, nhật ký thay đổi:

```yaml
changes:
  - at: 2026-12-05T09:12:00+07:00
    reason: Limit cut to 1000 characters
    added: []
    removed: []
    changed: [FR-002]
```

</details>

## Benchmark

Đo ngày 09-12-2026; dữ liệu đầy đủ, mã chấm điểm và lệnh để chạy lại nằm trong [`docs/benchmarks/`](docs/benchmarks/).

### Plan Atlas so với chạy thường, Spec Kit và superpowers

Mọi lượt chạy có cùng đầu vào: bản sao của cùng một repo Python nhỏ ([`bench/compare/fixture`](bench/compare/fixture)), cùng yêu cầu tính năng ([`bench/compare/request.md`](bench/compare/request.md)) và cùng lời dặn làm đến hết, không hỏi lại. Khác biệt duy nhất là một câu chỉ định cách làm, và mỗi cách chỉ được cài vào repo của chính lượt chạy đó. Các lượt chạy trong Claude Code: mỗi model 6 lượt Plan Atlas và 2 lượt cho mỗi cách còn lại.

**Độ hoàn thiện** (trên 100): 21 test chấp nhận ẩn mà agent không thấy (50 điểm), số bản cài đặt cố tình sai trong 10 bản bị test của agent bắt được (25), bộ test của agent chạy đạt (10), và có spec, plan, danh sách task viết ra (15). **Điểm tổng** = 0,6 × độ hoàn thiện + 0,4 × hiệu quả token (độ hoàn thiện trên mỗi token quy đổi, so với cách tốt nhất).

| cách làm | Opus 5.5: hoàn thiện | Opus 5.5: chi phí | DeepSeek V4.1 Flash: hoàn thiện | DeepSeek: token quy đổi | điểm tổng (Opus / DeepSeek) |
|---|---:|---:|---:|---:|---:|
| Claude Code chạy thường | 85,0 | $0,25 | 83,8 | 66.933 | 91,0 / 90,2 |
| Spec Kit 1.4.10 | 100,0 | $0,86 | 100,0 | 257.738 | 72,7 / 72,4 |
| Plan Atlas | 100,0 | $1,00 | 100,0 | 355.865 | 69,5 / 69,0 |
| superpowers 7.0.2 | 96,2 | $0,93 | 98,8 | 437.202 | 68,8 / 66,5 |

Trung vị. Token quy đổi = input + 1,25 × cache write + 0,1 × cache read + 5 × output.

- Mọi lượt đều đạt đủ 21 test ẩn: với yêu cầu nhỏ và rõ, chỉ riêng model đã làm đúng hành vi, và chạy thường rẻ hơn hẳn.
- Spec Kit đạt 100 ở mọi lượt, Plan Atlas ở mọi lượt trừ một (97,5, test của nó bỏ sót một bản sai): có spec, plan, danh sách task, và test bắt được các bản sai. superpowers bỏ sót một hoặc hai bản sai ở ba trong bốn lượt.
- Plan Atlas xếp thứ ba trên cả hai model. Nó cần nhiều lượt trao đổi nhất trong các quy trình (Opus 35–50, DeepSeek 52–72), và đó là thứ quyết định chi phí của nó. Những gì nó thêm vào mà benchmark này không chấm: độ phủ dựa trên bằng chứng, làm tiếp qua nhiều session, và ứng dụng web. Chi tiết và giới hạn: [compare-methods](docs/benchmarks/2026-12-compare-methods.md).

### Bớt token trong bản này

Hai thay đổi: các bước chỉ đọc đọc plan dạng gọn một lần và `record_converge` trả về bản tóm tắt; các tool ghi (`create_feature`, `update_spec`, `set_track`, `write_doc`, `write_checklist`) trả về bản tóm tắt thay vì cả feature.

Cả quy trình từ một yêu cầu tính năng (cùng đầu vào như trên), Plan Atlas trước và sau các thay đổi, trung vị:

| model | output của tool Plan Atlas | token quy đổi | chi phí |
|---|---:|---:|---:|
| Claude Opus 5.5 | 59.262 → 19.744 B (−67%) | 349.584 → 284.329 (−19%) | $1,25 → $1,00 (−20%) |
| DeepSeek V4.1 Flash | 157.386 → 57.678 B (−63%) | 505.189 → 355.865 (−30%) | – |

Mọi lượt vẫn đạt đủ 21 test ẩn. Riêng phần đọc plan dạng gọn, đo trên một tính năng seed sẵn (analyze → implement 3 task → một vòng converge, mỗi bên 3 lượt), có thử thêm OpenAI gpt-5 qua một vòng agent tối giản dùng cùng tool và skill:

| model | output của tool Plan Atlas | token quy đổi |
|---|---:|---:|
| Claude Opus 5.5 | −33% | −8% |
| DeepSeek V4.1 Flash | −26% | −11% |
| OpenAI gpt-5 | −4% | +4% (nhiễu) |

Phát lại các lời gọi tool của cả quy trình trên một tính năng 20 task: 102.509 → 68.489 token ước tính nhờ bản tóm tắt của tool ghi, và −91% so với quy trình trước đợt giảm token đầu tiên (0.4.0). Chi tiết: [token diet](docs/benchmarks/2026-12-token-diet.md).

## Kiến trúc

<p align="center"><img src="docs/images/architecture.vi.svg" alt="Kiến trúc Plan Atlas: Claude Code gọi plan-atlas mcp qua MCP stdio và plan-atlas hook qua hook; cả hai cập nhật chỉ mục SQLite, bộ theo dõi file giữ chỉ mục khớp với các plan Markdown trong ~/.plan-atlas/plans, và plan-atlas server ở 127.0.0.1 đọc chỉ mục rồi đẩy cập nhật tới trình duyệt qua SSE. Ba phần plan-atlas là một file thực thi Rust." width="900"></p>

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
