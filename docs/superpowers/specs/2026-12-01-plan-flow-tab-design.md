# Tab "Luồng" (Flow) cho plan — Design

Ngày: 2026-12-01 · Trạng thái: chờ duyệt · Quy mô: thay đổi nhỏ, chỉ frontend

## Mục đích

Người xem plan (dev và người không chuyên) cần thấy ngay **thứ tự thực hiện** các task: task nào phải chờ task nào, task nào chạy song song được, task nào độc lập. Tab này cũng là nền cho tính năng "Chạy task" sau này (chỉ task đã sẵn sàng mới chạy được).

## Mục tiêu / Không làm / Thất bại nếu

- **Mục tiêu:** tab thứ ba `🔀 Luồng` ngang hàng Document và Tasks; sơ đồ xếp tầng trái→phải suy ra từ `depends_on`; màu theo trạng thái; tô critical path; bấm task mở panel bên phải.
- **Không làm:** sửa phụ thuộc bằng kéo thả, đổi định dạng plan, nút Chạy task, kiểm tra phụ thuộc phía Rust.
- **Thất bại nếu:** sơ đồ không cho thấy thứ tự/song song (kiểu đồ thị lơ lửng), vượt ngân sách JS 200 KB, hoặc vỡ với plan có dữ liệu xấu (vòng, id không tồn tại).

## Approaches đã xét

- **A. Tự viết thuật toán xếp tầng + SVG — đã chọn.** Không thêm thư viện, kiểm soát được "cột = đợt", test được, nhỏ.
- B. dagre — chồng chéo gọn hơn nhưng +25–30 KB gzip, ít bảo trì, khó ép cột theo đợt.
- C. Dùng lại d3-force (Graph hiện có) — không thể hiện thứ tự, sai mục đích.

## Thiết kế

**Định tuyến.** `PlanTab = 'docs' | 'tasks' | 'flow'`; URL `#/plan/<id>/flow`. Thêm link trong `.subtabs` của `pages/Plan.svelte`, chuỗi i18n `plan.tabFlow` (en: "Flow", vi: "Luồng") cùng các chuỗi chú thích/cảnh báo.

**Thuật toán** (`web/src/lib/flow.ts`, hàm thuần, có `flow.test.ts`):
1. Đầu vào: `plan.tasks`. Bỏ qua `depends_on` trỏ tới id không tồn tại → ghi cảnh báo `unknown_dep`.
2. Phát hiện vòng (DFS); cạnh tạo vòng bị loại khỏi bố cục và vẽ nét đứt màu cảnh báo (`--warn`) → cảnh báo `cycle`.
3. **Đợt** = độ dài chuỗi phụ thuộc dài nhất tới task (task không phụ thuộc = đợt 1).
4. **Độc lập** = task không có cạnh vào lẫn ra → nhóm riêng "Độc lập" bên dưới, không chiếm cột đợt 1. (Nếu mọi task đều độc lập, hiện một hàng.)
5. Thứ tự trong cột: khởi đầu theo thứ tự task trong plan, rồi vài lượt barycenter (trái→phải, phải→trái) để giảm cắt nhau.
6. **Critical path** = chuỗi dài nhất (theo số task; hoà thì chọn chuỗi đầu tiên theo thứ tự plan).
7. Đầu ra: `{ nodes: {id, wave, row}[], edges: {from, to, critical, broken}[], independent: id[], warnings }`.

**Hiển thị** (`components/FlowView.svelte`):
- SVG; ô task hiển thị `TASK-00x`, tên (cắt bớt), chip trạng thái + pips độ phức tạp (tái dùng style hiện có). Tiêu đề cột "Đợt 1, 2, …".
- Mũi tên cong Bézier từ phải ô nguồn sang trái ô đích; cạnh critical đậm/màu nhấn; task trên critical path có viền nhấn.
- Màu nền ô theo `TaskStatus` dùng biến màu sẵn có của board (todo / in_progress / review / done). Task đang chạy (từ live activity) có hiệu ứng nhấp nháy nhẹ nếu dữ liệu live có sẵn trên trang — không bắt buộc.
- Hover một task: làm mờ các task không nằm trên chuỗi trước/sau của nó.
- Bấm hoặc Enter trên ô → `drawer.open({ type: 'task', plan, task })`. Ô có `tabindex=0`, `role="button"`, `aria-label`.
- Sơ đồ rộng hơn màn hình → cuộn ngang trong khung (không zoom/pan ở v1). Trên điện thoại vẫn cuộn ngang.
- Cảnh báo (`cycle`, `unknown_dep`) hiện trong hộp `.warnbox` như cảnh báo plan hiện có, liệt kê task liên quan.
- Plan không có task → thông báo `plan.noTasks` như tab Tasks.
- Hỗ trợ light/dark qua token CSS hiện có; ghi chú (legend) nhỏ: đợt, song song, critical path.

## Để builder tự quyết

Kích thước ô/khoảng cách cụ thể, số lượt barycenter, cách cắt tên, chi tiết animation; có/không có tooltip đầy đủ tên task.

## Kiểm thử

- `flow.test.ts`: chuỗi thẳng, kim cương (diamond), nhiều gốc, task độc lập, vòng, id không tồn tại, plan rỗng, critical path.
- `router.test.ts`: parse/format `flow`.
- Test component: render đúng số ô, click mở drawer.
- `npm run check`, `npm test`, `npm run size` (≤ 200 KB) phải qua.
