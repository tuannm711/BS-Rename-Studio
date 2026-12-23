# HANDOFF — Smart Rename Studio / Bắt đầu phát triển M0

**Nguồn bắt buộc:**
- `Smart_Rename_Studio_UI_Functional_Spec_v0.2.md`
- `Smart_Rename_Studio_Technical_Architecture_v0.3.md`
- `Smart_Rename_Studio_UI_Prototype.html` (chỉ để tham khảo UX, không phải production)

**Phạm vi phát hành:** V1 + V2 hợp nhất trong một lần phát triển. Metadata ảnh/audio/video/PDF/Office, Excel/CSV mapping, Rename Core, safe execution và recovery đều thuộc phạm vi bắt buộc.

## Prompt giao Codex

Bạn đóng vai kỹ sư trưởng của Smart Rename Studio, ứng dụng Windows C#/.NET 10/WPF, offline-first. Đọc toàn bộ hai đặc tả trước khi viết code. Không suy đoán rằng prototype HTML là ứng dụng đã được lập trình.

**Nhiệm vụ lượt này CHỈ gồm `SRS-001` và `SRS-002` (M0 Foundation):**

1. Khởi tạo solution + project structure theo mục B1 trong v0.3, giữ dependency một chiều theo mục B2; cấu hình `global.json`, `Directory.Packages.props`, `.editorconfig`, README, Windows CI cơ bản.
2. Tạo các immutable domain models, error taxonomy và interfaces cốt lõi theo mục B3 (thiết kế C# thực sự compile được), có DI registration skeleton. Nếu phát hiện contract nào mâu thuẫn, đề xuất ADR nhỏ thay vì tự đổi scope.
3. Tạo xUnit/NUnit test projects và tests cho serialization contract, structured validation errors, dependency boundaries; bảo đảm `dotnet restore`, `dotnet build`, `dotnet test` chạy được trên Windows.
4. Tạo `AGENTS.md`, `docs/architecture`, `docs/work-tracking/current-work.md`, `docs/work-tracking/work-debt.md` và ghi rõ các milestone còn lại. Cập nhật tiến độ thực tế, không đánh dấu done khi chưa build/test.
5. Chỉ tạo UI shell nếu có thể triển khai sạch và không làm lệch nhiệm vụ; không viết parser/rename executor giả để “demo hoàn thành”.

**Quy tắc bất biến:**
- Preview và Execute sử dụng cùng evaluator.
- Metadata Engine là core; không chuyển sang “V2 sau này”.
- Không ghi đè mặc định; mọi file mutation phải validate, lập plan, journal và có recovery inspection.
- Excel/CSV phải xử lý ambiguous mapping, số 0 đầu và export formula injection.
- Không ép shell command từ tên file; metadata provider đọc dữ liệu, không sửa nội dung file.
- Không để một lỗi đọc metadata làm crash ứng dụng hoặc toàn batch.
- Không tạo mock giả cho acceptance test production.

**Đầu ra mỗi lượt:**
- Danh sách thay đổi và các file đã sửa/tạo.
- Kết quả lệnh build/test nguyên văn và môi trường chạy.
- Tiêu chí acceptance nào đạt, tiêu chí nào chưa đạt.
- Vấn đề/rủi ro còn tồn và tác vụ kế tiếp chính xác.
- Không tự nhảy sang milestone mới khi M0 chưa đạt exit gate.

**Exit gate M0:** clean build Windows, unit tests chạy được, dependency graph không vòng, hợp đồng model/interface ổn định, docs/roadmap và CI hiện diện. Không được nói rằng phần mềm đã đổi tên file thực tế ở giai đoạn này.
