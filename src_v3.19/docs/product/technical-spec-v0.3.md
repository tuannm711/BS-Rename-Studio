# SMART RENAME STUDIO
## Đặc tả kỹ thuật & kế hoạch triển khai cho Codex — v0.3

**Ngày soạn:** 30/10/2026  
**Trạng thái:** Bản thiết kế triển khai (proposed), chưa có mã nguồn production  
**Tài liệu đầu vào:** `Smart_Rename_Studio_UI_Functional_Spec_v0.2.md`, `Smart_Rename_Studio_UI_Prototype.html`  
**Phạm vi:** GỘP V1 + V2 vào MỘT lần phát triển, MỘT đợt phát hành đầu tiên  
**Ưu tiên sản phẩm:** (1) an toàn file; (2) metadata đa định dạng; (3) dễ sử dụng; (4) hiệu năng; (5) mở rộng, bảo trì

> Tài liệu này là **phần tiếp nối** của v0.2, không thay thế các yêu cầu giao diện đã thống nhất. Khi bất đồng: yêu cầu người dùng mới nhất > quyết định được xác nhận ở v0.3 > v0.2 > prototype minh họa. Mọi thay đổi scope phải được ghi nhận bằng quyết định thiết kế (ADR).

---

# A. Quyết định thiết kế nền tảng

## A1. Phạm vi phát hành

**Bắt buộc có trong phát hành đầu tiên:**

- 8 màn hình: Quick Rename, Advanced Rename, Metadata Explorer, Metadata Rule Builder, Excel/CSV Mapping, Preset Library, History & Recovery, Settings.
- File workspace thống nhất, danh sách file có lọc/tìm kiếm/sắp xếp/chọn cột; duyệt thư mục con, kéo thả; rename file và folder.
- Rule pipeline: replace, regex, wildcard, prefix/suffix, insertion/removal, case, Unicode, counter, template, condition, scope, file extension, copy/move/sort folders.
- Metadata đa định dạng: system, ảnh, audio, video, PDF, Office; field explorer, tag search, batch compare, normalized variables, missing-value policy.
- Excel/CSV: import/export, sheet selection, key mapping, conflict resolution, exact matching, preserve leading zeros where meaningful.
- Xem trước với diễn giải từng bước; kiểm tra trùng tên và xung đột toàn batch; manual override tên kết quả.
- Durable history, undo/redo khi an toàn, recovery sau crash, log và báo cáo.
- CLI, tích hợp Explorer theo cơ chế được Windows hỗ trợ; settings VI/EN, sáng/tối; installer + portable.

**Chưa nằm trong lần phát hành đầu:** Folder Watch/scheduler, marketplace plugin, script execution tùy ý, AI bắt buộc, chỉnh sửa trực tiếp metadata trong nội dung file, cloud sync. Không được vì thế mà giảm chất lượng Metadata Engine đọc dữ liệu.

## A2. Nền tảng/công nghệ

| Thành phần | Chọn | Giải thích / điều kiện |
|---|---|---|
| OS mục tiêu | Windows 11 x64; Windows 10 Enterprise/LTSC hỗ trợ .NET 10 khi phù hợp | Không hứa tương thích mọi bản Windows 10 hết vòng đời |
| Runtime | .NET 10 LTS / C# | Pin SDK bằng `global.json`, update bản vá có kiểm thử |
| Desktop | WPF + MVVM | Khả năng dữ liệu bảng lớn, bàn phím, UI virtualization |
| Design system | Fluent-inspired theme + shared UI components | Giao diện đồng bộ, 2 theme, VI/EN; tránh ràng buộc toàn app với một thư viện không rõ license |
| Database | SQLite (user-local); WAL và migrations | Trạng thái workspace, journal, cache, presets |
| Preset | JSON với `schemaVersion` | Nhập/xuất độc lập, có validator và migration |
| Metadata | ExifTool adapter; ffprobe adapter; System, PDF, Office providers | Provider có capability và provenance; reader-only |
| Excel | `.xlsx/.xlsm` qua adapter OpenXML/ClosedXML (cần benchmark); `.xls` dùng adapter khác | Không giả định ClosedXML đọc được `.xls` |
| CSV | Streaming parser có cấu hình encoding/quote/delimiter | Xử lý hàng lớn, mapping rõ ràng |
| Installer | Installer x64; portable ZIP | Test thư mục Program Files và không admin/portable |
| CI | Windows runner: build, tests, package, SBOM | Kiểm chứng thực tế trên Windows, không dựa Linux-only |

**Phải xác minh trước đóng gói:** phiên bản/license cụ thể của ExifTool, ffprobe và mọi NuGet package; điều kiện phân phối, thông báo bản quyền, nguồn/binary provenance. Việc đề xuất công cụ KHÔNG đồng nghĩa license redistribution đã được thông qua.

## A3. Quy tắc kỹ thuật không được vi phạm

1. Một canonical Rule Evaluator được dùng bởi preview, dry run và execution.
2. Preview chạy trên snapshot của workspace+rules+metadata+mapping+sort-order. Nếu nguồn đổi, snapshot bị đánh dấu stale và phải validate lại.
3. Không ghi đè file đích mặc định; không xóa file do engine tạo tên trùng; không làm biến mất file nguồn khi lỗi.
4. Tất cả đường dẫn được xử lý như dữ liệu không tin cậy, không nối chuỗi để chạy command shell.
5. Metadata parser chỉ đọc; timeout, cancellation, giới hạn resource, log lỗi mà không làm crash UI.
6. Mọi bước filesystem thay đổi phải ghi journal với state rõ ràng trước/sau; phục hồi có kiểm tra thực trạng.
7. UI không được trực tiếp gọi File.Move/File.Delete: chỉ gọi application services.
8. Dữ liệu riêng tư (GPS, EXIF, đường dẫn người dùng) chỉ ở máy cục bộ; không telemetry nội dung file.
9. Không tự ý tiếp tục các thao tác gây mất dữ liệu sau crash; hiển thị kế hoạch resume/recovery để người dùng xác nhận.
10. Không mặc định coi ngày tạo file Windows = ngày chụp hoặc ngày quay.

---

# B. Kiến trúc solution và module

## B1. Cấu trúc repository đề xuất

```text
Smart-Rename-Studio/
├── README.md
├── AGENTS.md                     # quy tắc cho AI coding agent
├── global.json
├── Directory.Build.props
├── Directory.Packages.props       # central package management
├── SmartRenameStudio.slnx
├── .editorconfig
├── docs/
│   ├── architecture/
│   │   ├── system-overview.md
│   │   ├── metadata-contract.md
│   │   ├── rule-language.md
│   │   ├── rename-safety.md
│   │   ├── persistence.md
│   │   └── adr/
│   ├── product/
│   │   ├── functional-spec-v0.2.md
│   │   └── technical-spec-v0.3.md
│   ├── work-tracking/
│   │   ├── roadmap.md
│   │   ├── current-work.md
│   │   └── work-debt.md
│   ├── testing/
│   │   ├── acceptance-matrix.md
│   │   ├── metadata-coverage.md
│   │   └── benchmark-protocol.md
│   └── compliance/third-party-licenses.md
├── src/
│   ├── SmartRename.Desktop/       # WPF startup, views, MVVM, localization
│   ├── SmartRename.Application/   # orchestration/use-cases
│   ├── SmartRename.Domain/        # immutable models, typed rules, policies
│   ├── SmartRename.Rules/         # parser/AST/evaluator, counters, conditions
│   ├── SmartRename.Metadata/      # canonical fields, provider contract, cache
│   ├── SmartRename.Metadata.ExifTool/
│   ├── SmartRename.Metadata.Ffprobe/
│   ├── SmartRename.Metadata.Documents/
│   ├── SmartRename.Mapping/       # CSV/XLSX/XLS adapters, mapping validation
│   ├── SmartRename.Filesystem/    # scan, plan, filesystem operations
│   ├── SmartRename.Persistence/   # SQLite, migrations, journal
│   ├── SmartRename.Windows/       # Explorer/Windows integration
│   └── SmartRename.Cli/           # noninteractive/preview-first entrypoint
├── tests/
│   ├── SmartRename.UnitTests/
│   ├── SmartRename.ContractTests/
│   ├── SmartRename.IntegrationTests/
│   ├── SmartRename.RecoveryTests/
│   ├── SmartRename.UITests/
│   └── SmartRename.Benchmarks/
├── testdata/
│   ├── manifest.json
│   ├── metadata-fixtures/         # chỉ dữ liệu được phép phân phối
│   ├── mappings/
│   └── filesystem-scenarios/
├── build/
│   ├── installer/
│   └── scripts/
└── .github/workflows/
    ├── ci-windows.yml
    └── release-windows.yml
```

**Phụ thuộc một chiều:** `Desktop/Cli -> Application -> Domain`; các `Metadata.*`, `Filesystem`, `Persistence`, `Mapping` implement interfaces khai báo ở Application/Domain; rules engine không gọi thẳng WPF/SQLite/ExifTool. Tránh project tham chiếu vòng. Các adapter được inject qua DI. CLI dùng cùng services và cùng quy tắc kiểm tra như UI.

## B2. Luồng xử lý

```text
User input (UI/CLI)
  -> Workspace Manager
  -> Scanner / File Identity
  -> Metadata Requirement Planner
       -> Provider Registry -> ExifTool / ffprobe / Documents / System
       -> Metadata Normalizer -> Bounded Cache
  -> Mapping Resolver (optional)
  -> Rule AST Evaluator (pure/deterministic)
  -> Preview Snapshot
  -> Whole-batch Validator
  -> Execution Planner (dependencies + temporary paths)
  -> Revalidate environmental preconditions
  -> Durable Operation Journal
  -> Filesystem Executor
  -> History / Reports / Conditional Undo
```

## B3. Hợp đồng dịch vụ (mã minh họa, không phải code build-ready)

```csharp
public interface IFileScanner
{
    IAsyncEnumerable<FileEntry> EnumerateAsync(ScanOptions options, CancellationToken ct);
}

public interface IMetadataProvider
{
    string ProviderId { get; }
    bool CanRead(FileDescriptor file, MetadataRequest request);
    Task<MetadataReadResult> ReadAsync(FileDescriptor file, MetadataRequest request, CancellationToken ct);
}

public interface IMetadataService
{
    Task<MetadataBundle> GetAsync(FileDescriptor file, IReadOnlySet<string> requiredKeys,
                                  MetadataPolicy policy, CancellationToken ct);
}

public interface IRuleCompiler
{
    RuleCompileResult Compile(RuleSetDefinition definition);
}

public interface IPreviewService
{
    IAsyncEnumerable<PreviewChange> PreviewAsync(WorkspaceSnapshot snapshot, CancellationToken ct);
}

public interface IOperationPlanner
{
    Task<OperationPlanResult> PlanAsync(ValidatedPreview snapshot, CancellationToken ct);
}

public interface IOperationExecutor
{
    Task<OperationResult> ExecuteAsync(ApprovedOperationPlan plan, CancellationToken ct);
}

public interface IRecoveryService
{
    Task<RecoveryInspection> InspectAsync(Guid operationId, CancellationToken ct);
    Task<RecoveryResult> ApplyAsync(ApprovedRecoveryPlan plan, CancellationToken ct);
}
```

Interface này là hợp đồng nghiệp vụ, không ép triển khai theo tên gọi chính xác; khi bắt đầu coding cần tạo types và compile được trước khi xây UI. Domain models immutable; lỗi nghiệp vụ trả structured errors (code, location, remediation) thay vì chỉ exception message.

---

# C. Metadata Engine — hợp đồng và hành vi chi tiết

## C1. Metadata canonical registry

**Không đồng nhất raw tag và canonical field.** Raw ExifTool/XMP/ffprobe có thể đặt tên gần nhau nhưng khác ý nghĩa. Registry khai báo canonical key, type, units, candidate sources, conflict policy và formatter.

| Canonical key | Kiểu | Nguồn ứng viên | Quy tắc |
|---|---|---|---|
| `File.Name` | String | filesystem | Bao gồm extension |
| `File.BaseName` | String | filesystem | Không gồm extension |
| `File.Extension` | String | filesystem | Thống nhất chính sách có/không dấu `.` |
| `File.Parent` | String | filesystem | Tên thư mục cha, không phải path đầy đủ |
| `File.SizeBytes` | Int64 | filesystem | Dung lượng byte |
| `File.CreatedUtc` | Instant | filesystem | Thời gian tạo entry trên FS |
| `File.ModifiedUtc` | Instant | filesystem | Thời gian sửa FS |
| `Exif.DateTaken` | LocalDateTime/OffsetDateTime | EXIF DateTimeOriginal, XMP có ý nghĩa tương đương khi được cấu hình | Phải lưu provenance + timezone semantics |
| `Exif.CameraMake` | String | image metadata | Hãng, không tự suy đoán từ filename |
| `Exif.CameraModel` | String | image metadata | Model camera |
| `Exif.ISO` | Number | image metadata | Numeric |
| `Exif.GPSLatitude`/`GPSLongitude` | Double | EXIF/XMP GPS | Có kiểm soát quyền riêng tư |
| `Audio.Artist` | String/List | ID3, Vorbis, MP4 | Quy định policy nhiều tác giả |
| `Audio.Album` | String | audio tags | Không có -> Missing |
| `Audio.Title` | String | audio tags | Không mặc định lấy File.BaseName |
| `Audio.Track` | Integer | audio tags | Track 2/12 -> 2, total lưu riêng |
| `Audio.Duration` | Duration | parser | Thời lượng thực, formatter an toàn |
| `Video.Width`/`Video.Height` | Int32 | stream info | Chọn video stream ưu tiên rõ ràng |
| `Video.Fps` | Rational/Double | stream info | Frame rate phân số cần chính sách |
| `Video.Duration` | Duration | format/stream | Giá trị có provenance |
| `Video.Codec` | String | stream info | Codec stream ưu tiên |
| `Pdf.Author`/`Pdf.Title` | String | PDF document info/XMP | Trường thiếu -> Missing |
| `Pdf.Pages` | Integer | PDF parser | File encrypted -> trạng thái riêng |
| `Office.Author`/`Office.Title` | String | Office core properties | Không tự lấy tên người đăng nhập |
| `Office.Created` | Local/OffsetDateTime | Office properties | Timezone policy tường minh |
| `Excel.<ColumnName>` | Typed cell value | mapping snapshot | Tồn tại chỉ khi row matched |
| `Counter` | Integer | rule evaluator | Dựa trên deterministic ordering |

Namespace key là API của Smart Rename Studio, **không phải tên trả ra nguyên bản bởi ExifTool hoặc ffprobe**. Registry versioned; biến cũ không được bị đổi nghĩa âm thầm.

## C2. Mô hình trường metadata

```csharp
public enum MetadataState {
    Present, Missing, Unsupported, AccessDenied,
    Encrypted, Malformed, Timeout, ProviderFailed, Cancelled
}

public enum MetadataValueKind {
    Text, Integer, Decimal, Boolean, Instant,
    LocalDateTime, Duration, Coordinates, TextList, Raw
}

public sealed record MetadataField(
    string CanonicalKey,
    MetadataValueKind Kind,
    object? NormalizedValue,
    string? RawValue,
    string RawTag,
    string ProviderId,
    MetadataState State,
    string? TimezoneSemantics,
    string? Unit,
    IReadOnlyList<string> Warnings);
```

**Quy tắc:**

- Không ép `Missing`, `Unsupported`, `Malformed` thành chuỗi rỗng; formatter xử lý qua fallback policy.
- Mỗi trường có `ProviderId`, `RawTag` và `Warnings`. Inspector có thể cho xem tất cả raw tags riêng, không mất thông tin ngoài canonical registry.
- Một key có nhiều candidate: giữ toàn bộ provenance; canonical resolver chọn theo policy và ghi lý do.
- Trường ngày không chứa múi giờ cần dùng `LocalDateTime` hoặc unknown-offset, KHÔNG tự gán UTC.
- Metadata có nhiều giá trị (multiple artists, keywords): giữ array gốc; formatter có separator được cấu hình.
- GPS mặc định ẩn khỏi cột bảng/CSV trừ khi người dùng chủ động bật.

## C3. Provider routing & chiến lược tối ưu

1. Scanner đọc file descriptors tối thiểu, không đọc toàn bộ metadata trong một lượt nếu chưa dùng.
2. Rule Compiler tính `requiredMetadataKeys`; Metadata Planner chỉ yêu cầu trường cần thiết cho preview, filter, sort, rule hoặc cột đang xem.
3. File system provider luôn sẵn sàng.
4. ExifTool provider: metadata image, audio và các tag hỗ trợ; sử dụng **process executable có kiểm soát**; định dạng JSON cho response; có session/pool nếu benchmark xác nhận lợi ích.
5. ffprobe provider: streams, container, duration, codec, dimensions, bitrate, tags; JSON machine-readable.
6. Document providers: PDF/Office; phân biệt PDF password/encrypted, unsupported legacy Office, malformed OOXML/ZIP.
7. Provider chạy bounded concurrency; một file lỗi không làm dừng batch; timeout/tùy chọn retry theo lỗi.
8. Không gọi shell `cmd /c`; lập `ProcessStartInfo.ArgumentList`, file path truyền như tham số riêng; hạn chế process resource, stderr capture và process-tree kill khi timeout/hủy.
9. Nếu provider không được đóng gói hoặc lỗi phiên bản, Settings hiển thị diagnostics; chức năng phụ thuộc phải cảnh báo rõ, không trả dữ liệu giả.

**Cache key đề xuất:** volume+file ID (khi có), normalized path, length, last-write UTC, file attributes/metadata provider version, canonical registry version và fingerprint bổ sung tùy độ tin cậy. Cache invalidation khi signature không khớp; không dùng mtime duy nhất để khẳng định không có thay đổi. Với network share không có stable file ID, dùng conservative snapshot. Cache bounded-size, LRU; sqlite-backed optional cho metadata lớn. Tránh lưu GPS trong log mặc định.

**Độ ưu tiên:** Metadata của file đã chọn > metadata trong viewport > metadata cần tính rule > background indexing. Giới hạn số worker theo HDD/SSD/network, không mặc định worker = CPU count khi chạy tool ngoài.

## C4. Ma trận khả năng và kiểm thử định dạng

Nhóm file hỗ trợ *theo khả năng thực tế của parser*, cần fixture và capability registry rõ ràng:

- Image: JPG/JPEG, PNG, TIFF, WebP, HEIC/HEIF, RAW phổ biến (CR2/CR3/NEF/ARW/DNG...). Ảnh có thể thiếu EXIF hoặc mất EXIF sau xử lý.
- Audio: MP3, FLAC, OGG, M4A/MP4 audio, WAV; tag của WAV không đồng nhất.
- Video: MP4, MOV, MKV, AVI, WMV; một container có nhiều video/audio streams phải chọn deterministic primary stream.
- Documents: PDF, DOCX, XLSX, PPTX; `.doc/.xls/.ppt` legacy dùng parser riêng hoặc báo rõ unsupported cho metadata không thể đọc, **riêng import dữ liệu `.xls` vẫn bắt buộc thuộc scope**.
- System: mọi tệp có thể duyệt; file inaccessible/lock/reparse points có trạng thái riêng.

**Chỉ tiêu metadata coverage:** Từng định dạng có ít nhất file hợp lệ có tag, hợp lệ không tag, malformed, encrypted/locked nếu áp dụng, non-ASCII metadata. Báo cáo năng lực từng provider (`Supported`, `Partial`, `Unsupported`) và danh sách tag test pass; không ghi nhãn 'mọi tag ở mọi file' nếu chưa đo.

---

# D. Rule Language, AST và tính xác định

## D1. Định nghĩa rule

```json
{
  "schemaVersion": 1,
  "id": "photo-date-camera-sequence",
  "name": "Ảnh theo ngày chụp - model - số",
  "scope": { "extensions": [".jpg", ".jpeg", ".heic", ".dng"] },
  "sort": [{ "field": "File.Parent", "direction": "asc" },
           { "field": "Exif.DateTaken", "direction": "asc", "nulls": "last" },
           { "field": "File.Name", "direction": "asc" }],
  "rules": [
    {"id":"r1","type":"TemplateName","enabled":true,
     "settings":{"template":"{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}_{Exif.CameraModel|UnknownCamera}_{Counter:000}",
                 "preserveOriginalExtension":true}},
    {"id":"r2","type":"SanitizeFileName","enabled":true,
     "settings":{"invalidCharacterReplacement":"_","trimTrailingDotsSpaces":true}}
  ]
}
```

JSON minh họa **grammar dự kiến**, không phải dữ liệu bắt buộc người dùng phải nhập tay. Rule Builder tạo các biểu thức theo UI. `fallback` phải được parser biểu diễn thành typed expression, không ghép literal tùy tiện.

## D2. Grammar tối thiểu

```text
Template      := (Text | EscapedBrace | Token)*
EscapedBrace  := '{{' | '}}'
Token         := '{' Expr ('|' FallbackExpr)? '}'
Expr          := Identifier (':' FormatSpec)?
Identifier    := Namespace '.' Field | 'Counter'
FallbackExpr  := Expr | QuotedLiteral
```

- Không hỗ trợ `eval` hay arbitrary C# trong template.
- Token unknown -> compile error có vị trí dòng/cột.
- Empty fallback/invalid formatter -> compile error.
- Rule condition là AST typed predicates (`Equals`, `Contains`, `HasValue`, `RegexMatch`, `GreaterThan`, `And/Or/Not`); Regex có timeout và giới hạn input.
- `FormatSpec` phụ thuộc type: date (`yyyyMMdd`), integer (`000`), duration (`hh-mm-ss`), list separator, Unicode sanitization. Không áp dụng date format lên string.
- Output final name luôn được sanitize/validate theo policy, không thể dùng `..` để thoát ra ngoài root đích.
- Tên file extension có policy riêng: giữ extension gốc, thay đổi extension có cảnh báo, hoặc template tự bao gồm extension theo lựa chọn explicit.

## D3. Đánh số xác định

- Counter chạy theo một **thứ tự được khóa trong snapshot**: sort fields + tie-breaker là canonical original path/file ID. Không lệ thuộc thứ tự hoàn tất metadata async.
- Cho phép reset theo group: folder, ngày, album, metadata field, hoặc không reset.
- Counter được tính trên tập file đủ điều kiện hoặc toàn tập theo lựa chọn được lưu trong rule.
- Sau khi preview, nếu người dùng thay sort/filter/scope thì preview hash thay đổi, kế hoạch cũ invalid.
- Manual override có precedence được định nghĩa: rule pipeline tạo `CalculatedName`, editor override tạo `EffectiveName`; UI đánh dấu override, không silently áp dụng rule lại làm mất tên người dùng sửa.

## D4. Snapshot hash & preview integrity

`PreviewSnapshotId` là hash hoặc ID version tham chiếu đầy đủ: workspace scan state, ruleSet schema+params, mapping import digest, canonical metadata values đã dùng, file fingerprints, ordering, normalize policy. Execution Planner chỉ chấp nhận snapshot vừa được validate và xác nhận. Trước mỗi mutation kiểm tra preconditions có thể xảy ra time-of-check/time-of-use; nếu sai -> stop/skip + journal, không ghi đè.

---

# E. Excel/CSV Mapping và dữ liệu bảng

## E1. Quy trình

`Chọn nguồn -> Parse/preview bảng -> Chọn sheet/range/header -> Chọn khóa ghép -> Kiểm tra tương ứng 1-1 -> Xây tên mới -> Validate -> Confirm -> Execute -> Export report`.

**Các chế độ mapping hỗ trợ:**

1. **Exact relative path**: `RelativePath` → file đang trong workspace, ưu tiên khi có nhiều folder.
2. **Exact name + parent**: `OriginalName` + `ParentFolder`.
3. **External key**: tên/mã trong dữ liệu người dùng; cần định nghĩa cách lấy external key từ file hoặc metadata.
4. **Manual row-to-file**: user xử lý hàng chưa ghép; lưu mapping choice vào snapshot.

Tên đơn lẻ chỉ được phép nếu xác định unique trong tập đang chọn. Fuzzy match chỉ đưa ra gợi ý, **không tự execute**. Các tùy chọn trim/case-fold/Unicode normalization phải được hiện rõ và có ảnh hưởng đến thống kê mismatch.

## E2. Bảo toàn giá trị

- CSV: đọc encoding có BOM, cho chọn UTF-8/UTF-8 BOM và legacy codepages, delimiter và quote; record row index chính xác.
- Excel: có chế độ `Cell raw / Display text / Explicit text`. Với mã `0001`, nếu cell lưu số 1 nhưng định dạng `0000` thì có thể lấy display `0001`; nếu người dùng buộc raw numeric thì cảnh báo mất leading zeros.
- Không tự thay đổi kiểu cột khi có ID, mã hồ sơ, mã dự án, số hợp đồng.
- Excel formula cell: rõ `cached value` hay `evaluated`; không thực thi macro, không chạy external links. Nếu cached formula result không có, hiển thị `Unavailable`/cảnh báo.
- CSV/XLSX xuất báo cáo có phòng ngừa **formula injection**: giá trị bắt đầu `=`, `+`, `-`, `@` cần escape hoặc xuất text theo policy; tuyệt đối không mặc định cho Excel thực thi công thức từ filename.
- Cảnh báo với các sheet quá lớn, stream/page; có thể chọn sample trước khi load toàn bảng.

## E3. Kết quả mapping

Mỗi row có `SourceRowId`, `MatchStatus` (`Matched`, `Unmatched`, `Ambiguous`, `Duplicate`, `Rejected`), `FileItemId` (nếu match), `ProposedName`, `ValidationIssues`, `Explanation`. Xuất CSV/XLSX gồm `OriginalPath`, `TargetPath`, `OriginalName`, `TargetName`, `RowKey`, `SourceRow`, `Status`, `ErrorCode`, `Reason`, `OperationId`.

---

# F. Rename Safety, transaction journal và Undo

## F1. Quy tắc phân loại thao tác

1. **Rename within same directory / same volume:** thay path hoặc name; nhanh nhưng phải xử lý dependency cycles.
2. **Move same volume:** có thể là metadata-only rename từ góc nhìn filesystem nhưng phụ thuộc loại filesystem/API; không giả định atomic toàn batch.
3. **Copy same/cross volume:** tạo file đích mới; chỉ đánh dấu hoàn tất sau khi xác minh policy.
4. **Move cross volume:** copy -> verify -> finalize -> xử lý xóa nguồn theo chính sách an toàn; không coi là rename nguyên tử.
5. **Rename folder:** đồ thị parent-child, paths trong batch phải được rebase; hạn chế link và junction.

Mặc định `overwrite=false`, không xóa file đích, không tự đổi extension, không xử lý symlink/junction recursively khi chưa có lựa chọn explicit. Các file read-only/hidden/system cũng cần chính sách riêng.

## F2. Kiểm tra toàn batch

- Tên rỗng, reserved names (CON/PRN/AUX/NUL/COM*/LPT* và trường hợp Windows liên quan), invalid chars, dấu chấm/khoảng trắng cuối, path length và component length theo filesystem/API thực tế.
- Xung đột hai proposed paths trong cùng directory (phân biệt case/Unicode theo filesystem đích), hiện hữu file ngoài batch, nested destination và self-descendant folder move.
- Paths UNC/network share, ổ removable, quyền, chênh lệch case sensitivity, offline mount, symlink/reparse, directory/file type mismatch.
- Không xem khối xử lý là an toàn chỉ vì `File.Exists` trả false trước khi chạy; revalidate điều kiện trong executor.
- Detect A→B và B→A, chu trình A→B→C→A, các lần rename chỉ thay chữ hoa/thường bằng rename temp deterministic unique.

## F3. Operation Plan

Kế hoạch gồm `OperationPlanId`, `PreviewSnapshotId`, `PlanVersion`, `SourceFingerprint`, `TargetPath`, `ActionKind`, `Preconditions`, `TempPath` nếu cần, `DependencyIds`, `VerificationMode` và `RiskFlags`. Có dry-run JSON human-readable để QA và CLI kiểm chứng.

**Ví dụ swap:**

```text
A.txt -> .srs-tmp-{opId}-01
B.txt -> A.txt
.srs-tmp-{opId}-01 -> B.txt
```

Tên tạm phải được kiểm tra là chưa tồn tại, thuộc đúng volume/directory policy và không trùng với file user; nếu bước thứ hai lỗi phải có phương án reverse/inspection.

## F4. Journal state machine

```text
Operation: Draft -> Validated -> Approved -> Executing
           -> Completed | CompletedWithErrors | Interrupted | Cancelled
           -> RecoveryInspected -> RecoveryApproved -> Recovered | NeedsManualAction

Step: Planned -> PreconditionChecked -> Started -> Applied -> Verified
      -> Completed | Failed | Skipped | UnknownAfterCrash
```

Journal ở SQLite transaction + flush/durability policy phù hợp; chỉ công bố `Completed` sau khi trạng thái filesystem được xác minh. Không được đặt `Completed` trước syscall. Khi crash có thể xảy ra ở khoảng giữa syscall và journal commit: khởi động lại dùng source/target/temp fingerprint để **reconcile**, không suy luận `Started` nghĩa là chắc chắn chưa làm.

**Cancel:** chỉ dừng tại ranh giới safe-point, không kill giữa copy đang xử lý mà không dọn/giữ file temp đúng cách; trạng thái file nào completed phải thể hiện chính xác. **Recovery:** trước khi resume/undo, đọc trạng thái mới, hiển thị diff và những bước không thể tự xử lý. Không force ghi đè để đạt 100% undo.

## F5. Copy/move qua ổ đĩa

- Copy vào tên đích tạm cùng thư mục đích, không copy trực tiếp ghi đè vào đích thật.
- Stream bytes; kiểm tra kích thước tối thiểu và tùy chọn hash khi người dùng yêu cầu high assurance; hash không thể thay thế mọi metadata/permission equivalence.
- Finalize bằng rename temp → final không overwrite sau khi kiểm tra lại; nếu điều kiện môi trường gây race, handle failure và giữ nguồn an toàn.
- **Move cross-volume** chỉ xóa nguồn sau verify theo policy (mặc định chế độ thận trọng). Nếu không chắc, kết quả là `CopiedNotDeleted` để user giải quyết.
- Giữ nhật ký mapping source, temp, target; cleanup temp không được xóa file không thuộc operation hoặc không xác minh được ownership.

## F6. File identity và các cạnh khó

- `FileItemId` là ID workspace ổn định; filesystem identity có thể gồm volume/file ID nếu có, nhưng không phải mọi filesystem cung cấp đáng tin cậy.
- Hardlinks: rename một entry không đồng nghĩa đổi tất cả link; xử lý rõ trong audit/report.
- Reparse/junction/symlink: mặc định không follow recursively để tránh vòng lặp và thay đổi ngoài phạm vi.
- NTFS alternate data streams, ACL, attributes, timestamps: ghi rõ chính sách bảo toàn và các trường hợp copy cross-volume không thể bảo đảm.
- Case-only rename, Unicode normalization và trailing dot/space phải được test thực tế trên Windows/NTFS và network shares.
- Windows có khả năng long-path theo cấu hình/manifest/API; đừng cam kết mọi đường dẫn dài hoạt động với mọi library/backend.

---

# G. SQLite persistence & migration

## G1. Bảng logic (đề xuất)

```text
Workspaces(WorkspaceId PK, Name, RootPolicyJson, CreatedUtc, UpdatedUtc)
FileItems(FileItemId PK, WorkspaceId FK, OriginalPath, CurrentPath,
          IdentityJson, SizeBytes, MtimeUtc, ScanState)
MetadataCache(CacheKey PK, FileItemId FK, ProviderId, RegistryVersion,
              DataJson, LoadedUtc, ExpiresUtc, Status)
RuleSets(RuleSetId PK, SchemaVersion, Name, DefinitionJson, UpdatedUtc)
WorkspaceRules(WorkspaceId FK, RuleSetId FK, ActiveSnapshotJson)
MappingJobs(MappingJobId PK, WorkspaceId FK, SourceUri, ImportConfigJson,
            MappingConfigJson, SourceDigest, Status)
MappingRows(MappingRowId PK, MappingJobId FK, SourceRow, KeyText,
            FileItemId, MatchStatus, DataJson, ErrorsJson)
Operations(OperationId PK, WorkspaceId FK, PlanJson, RulesSnapshotJson,
           SnapshotDigest, State, StartedUtc, EndedUtc)
OperationSteps(StepId PK, OperationId FK, SequenceNo, FileItemId,
               SourcePath, TargetPath, TempPath, PreconditionsJson,
               State, ErrorJson, LastUpdatedUtc)
OperationEvents(EventId PK, OperationId FK, StepId NULL,
                EventType, EventJson, WrittenUtc)
AppSettings(Key PK, ValueJson, UpdatedUtc)
SchemaMigrations(Version PK, AppliedUtc, Checksum)
```

`OperationSteps` và `OperationEvents` có indexes theo `OperationId`, `State`, `SequenceNo`; `MetadataCache` bounded cleanup; `FileItems` có index workspace+path. Toàn bộ JSON persisted có version. SQLite migrations có test nâng cấp và khôi phục DB; backups không tự xóa trong upgrade lỗi.

**Vị trí lưu:** Installed = `%LocalAppData%/SmartRenameStudio/`; Portable = thư mục `Data` cạnh binary khi ghi được, nếu không phải hỏi chọn nơi lưu hoặc chạy transient mode và hiển thị rõ. Không ghi config vào `Program Files` cần admin.

## G2. Phiên làm việc

Workspace giữ file list, rule set, sorted selection, cột hiện, filter, manual override, mapping references và UI layout; không tự lưu nội dung gốc của toàn bộ file. Khi mở workspace cũ: rescan/inspect file fingerprint, metadata cache có thể stale, preview cũ không auto-execute.

---

# H. UI workflows, CLI, Settings và trải nghiệm lỗi

## H1. Liên kết tám màn hình

| Màn hình | Đầu vào chung | Đầu ra / hành động |
|---|---|---|
| 01 Quick Rename | Workspace file list | Biến Quick UI thành rule set tương đương, preview |
| 02 Advanced Rename | Workspace + rules | Chuỗi rule có scope, step-by-step preview |
| 03 Metadata Explorer | File selection | Metadata fields, provenance, add columns, copy tokens |
| 04 Metadata Rule Builder | Metadata registry + sample files | Compiled AST, missing-value policy, preview explain |
| 05 Excel/CSV Mapping | Workspace + source table | Deterministic row-file mapping, preview |
| 06 Preset Library | Rules/metadata/mapping schema | Import/export versioned presets (không chạy ngay) |
| 07 History & Recovery | Operation journal | Inspect, export log, safe undo/resume |
| 08 Settings | Global/user preferences | Provider diagnostics, limits, themes, VI/EN, Explorer |

**Tất cả màn hình** có trạng thái loading/empty/partial/error, keyboard navigation, command palette hoặc tìm kiếm chức năng, hành động copy lỗi để báo cáo. WPF DataGrid cần kết hợp UI virtualization với paging/data virtualization; background updates phải được marshal an toàn về dispatcher. Không cho UI tự ý execute từ chọn preset.

## H2. CLI tối thiểu

```text
srs scan --input "D:\\Photos" --recursive --output scan.json
srs preview --workspace photos.srs --rules rules.json --report preview.csv
srs metadata --input "D:\\Photos" --keys Exif.DateTaken,Exif.CameraModel --out metadata.csv
srs execute --plan approved-plan.json --confirm-plan-digest <digest>
srs history --operation <id> --report history.json
srs recover --operation <id> --inspect
```

Đây là giao diện CLI dự kiến (chưa thực thi). `execute` không được chạy chỉ vì CLI có file plan; kiểm tra digest và preconditions. CLI xuất exit code rõ: `0 success`, `10 validation`, `11 partial`, `12 environment`, `13 recovery-required`, `20 internal` (đề xuất). JSON output versioned để automation sau này không phải scrape text.

## H3. Error taxonomy

| Code | Loại | UX |
|---|---|---|
| `FILE_NOT_FOUND` | File nguồn biến mất | Refresh/rescan |
| `ACCESS_DENIED` | Quyền truy cập | Bỏ qua hoặc chỉnh quyền, không tự nâng quyền |
| `FILE_IN_USE` | Lock/chia sẻ | Retry/skip |
| `INVALID_TARGET_NAME` | Tên không hợp lệ | Đánh dấu token/rule gây lỗi |
| `BATCH_DUPLICATE_TARGET` | Hai file cùng đích | Xem danh sách xung đột |
| `TARGET_ALREADY_EXISTS` | Có file ngoài batch | Không ghi đè |
| `METADATA_MISSING` | Tag không có | Fallback/skip/keep |
| `METADATA_UNSUPPORTED` | Provider chưa hỗ trợ | Xem capability/nguồn |
| `METADATA_TIMEOUT` | Parser quá thời gian | Retry/skip với giới hạn |
| `MAPPING_AMBIGUOUS` | Khóa ghép không duy nhất | Sửa khóa hoặc chọn thủ công |
| `SNAPSHOT_STALE` | Source/rules thay đổi | Validate lại |
| `RECOVERY_NEEDS_REVIEW` | Không chắc trạng thái | Mở Recovery Inspector |

---

# I. Kiểm thử và tiêu chí nghiệm thu

## I1. Test pyramid

- **Unit:** parser/AST, case/Unicode, token/date/timezone, counters, rule ordering, conflict graph, validation; test pure functions.
- **Contract:** mỗi provider dùng chung fixture và status semantics, mapping import adapters, serialization/schema migration.
- **Integration:** filesystem temp directory Windows; swap cycles, nested rename, same/cross-volume, UNC nếu lab hỗ trợ, permission, locked file, long path.
- **Fault injection:** crash giả lập tại từng journal boundary, copy interrupted, IO exception, disk full, network disconnect, corrupt cache/database.
- **UI:** điều hướng tám màn hình, keyboard/accessibility, virtualization, loading/error state, no silent changes.
- **E2E:** quét file thật -> metadata -> build rules -> mapping -> preview -> execute -> report -> conditional Undo.

## I2. Ma trận acceptance (bổ sung v0.2)

| ID | Kịch bản | Kết quả chấp nhận |
|---|---|---|
| E2E-01 | 1.000 ảnh JPEG có EXIF ngày chụp | Tên theo date-model-counter đúng, nội dung không bị sửa |
| E2E-02 | Ảnh HEIC/RAW thiếu một số tag | Các tag còn lại đọc được, missing có provenance |
| E2E-03 | MP3 nhiều Artist, Track `2/12` | Rule format nhất quán, không mất tổng track nếu có |
| E2E-04 | MKV nhiều video streams | Chọn primary stream deterministic, UI giải thích |
| E2E-05 | PDF encrypted hoặc corrupted | Provider error đúng, app không crash |
| E2E-06 | DOCX/XLSX/PPTX có custom properties | Explorer hiển thị raw tag/canonical nếu được hỗ trợ |
| E2E-07 | Excel mã `0001` theo number format | Có chế độ mapping display text và giữ `0001` |
| E2E-08 | CSV UTF-8 BOM và legacy encoding | Có lựa chọn encoding, không bị lỗi chữ Việt |
| E2E-09 | Hai thư mục cùng tên file | Mapping không ghép nhầm theo basename |
| E2E-10 | Excel một khóa ghép 2 file | `MAPPING_AMBIGUOUS`, execute bị chặn |
| E2E-11 | Rule A→B và B→A | Swap thành công hoặc stop an toàn, không mất file |
| E2E-12 | Cycle A→B→C→A | Temp plan chính xác, resume kiểm tra journal |
| E2E-13 | Rename folder parent+children | Đường dẫn cập nhật đúng, không mất child files |
| E2E-14 | Tên `CON`, trailing dot, invalid chars | Validate theo Windows/file system và cảnh báo |
| E2E-15 | Chỉ đổi chữ hoa/thường | Xử lý tốt trên NTFS và báo khác biệt share |
| E2E-16 | Ngắt ứng dụng tại bước `Applied` | Khởi động reconcile, không lặp move phá file |
| E2E-17 | Undo sau khi user sửa file đích | Không ghi đè, yêu cầu review |
| E2E-18 | Chuyển file qua volume khác bị ngắt | Source nguyên vẹn, temp cleanup/inspect chính xác |
| E2E-19 | 100.000 file nhiều thư mục | UI vẫn tương tác, progress, hủy an toàn; benchmark ghi số thực |
| E2E-20 | Metadata token không tồn tại | Compile error hoặc missing policy, không xuất literal `null` |
| E2E-21 | Múi giờ EXIF thiếu | Hiển thị unknown timezone, không tự cộng/trừ giờ |
| E2E-22 | CSV có tên bắt đầu `=HYPERLINK(...)` | Export không trở thành spreadsheet formula ngoài ý muốn |
| E2E-23 | Symlink/junction tạo vòng lặp | Scanner không đệ quy vô hạn |
| E2E-24 | Preset của schema cũ | Upgrade hoặc báo migration lỗi có mô tả, không mất dữ liệu |
| E2E-25 | Máy offline không cài runtime | Bản self-contained chạy với backend đóng gói đã kiểm chứng |
| E2E-26 | Đổi tên khi preview bị stale | Bị chặn cho đến revalidate |
| E2E-27 | Có file locked/unavailable trong batch | Các file khác được xử lý theo policy, báo partial rõ |
| E2E-28 | Từ giao diện chuyển Quick ↔ Advanced ↔ Metadata | File selection, sort và workspace state được giữ |

## I3. Benchmark protocol

**Workloads:** 1k, 10k, 100k files; trên SSD/HDD/SMB; 3 hỗn hợp: file system-only, ảnh EXIF, audio/video metadata. Ghi thời gian scan, thời gian có first preview, thời gian preview đủ, peak private bytes, CPU, metadata cache hit, cancellation latency và throughput. Có UI responsiveness test (dispatcher stall) khi cuộn 100k row.

**Mục tiêu ban đầu (để kiểm chứng, không hứa hiệu năng):**

- 100.000 entries không gây OOM trên PC kiểm thử RAM 16 GB.
- Thao tác cuộn, chọn, lọc không đóng băng kéo dài do xử lý synchronous; progress refresh giới hạn tần suất.
- Có cancel an toàn cả scanner, provider workers, preview và executor.
- Metadata parsing 1 file bị lỗi/timeout không làm cả batch fail.

Mọi con số timing cụ thể được chốt **sau benchmark môi trường chuẩn**, không đưa thông số vô căn cứ.

---

# J. Roadmap phát triển nội bộ (một lần phát hành)

**Mỗi milestone có yêu cầu demo, test và hoàn thiện docs. Không có nghĩa hoàn thành milestone là phát hành phiên bản bán thành phẩm.**

| Mốc | Phụ thuộc | Deliverable bắt buộc | Exit gate |
|---|---|---|---|
| M0. Foundation | Không | Solution, CI, lint, errors, SQLite migrations, UI shell, AGENTS, docs | Clean build Windows + tests |
| M1. Scanner & Workspace | M0 | File scanner, identity, virtualized list, filters, save/open workspace | 10k/100k scan test, cancel |
| M2. Rule & Preview | M1 | Rule schema/AST, Quick/Advanced, deterministic preview, validation | Unit tests quy tắc/xung đột |
| M3. Metadata Core | M1/M2 | Provider registry, ExifTool/ffprobe/documents, normalizer/cache, Explorer/Builder | Metadata coverage + errors |
| M4. Excel/CSV | M1/M2/M3 | Import sheet/CSV, exact mapping, column formulas, export, ambiguity UI | Mapping E2E + formula injection |
| M5. Safe Executor | M2/M3/M4 | Planner graph, temp names, journal, copy/move, history, undo/recovery | Fault-injection & Undo gates |
| M6. Integrations & UX | M1–M5 | Explorer, CLI, theme, VI/EN, presets, installer/portable | Accessibility + smoke tests |
| M7. Release hardening | M0–M6 | Windows compatibility, licensing, benchmark, package signing where available, regression | Toàn bộ acceptance xanh |

M3 metadata là **core milestone**, không được trì hoãn cho tới cuối M6. Rủi ro safety của M5 được nghiên cứu/kiểm thử song song từ M0 để tránh phát hiện kiến trúc sai quá muộn.

## J1. Backlog cấp triển khai (issue units)

| ID | Công việc | Phụ thuộc | Tiêu chí Done |
|---|---|---|---|
| SRS-001 | Tạo solution + project reference policy | — | Build và CI xanh |
| SRS-002 | Canonical error/model types, DI | 001 | Contract tests pass |
| SRS-003 | SQLite migration & workspace persistence | 002 | Upgrade/downgrade failure test |
| SRS-004 | Scanner, recursion policy, reparse safety | 002 | Enumerate+cancel+loop test |
| SRS-005 | WPF shared shell, grid, virtualization | 003,004 | 8 màn hình shell điều hướng |
| SRS-006 | Rule schema, parser, AST + serialization | 002 | Parser edge tests |
| SRS-007 | Deterministic rules evaluator/counter | 006 | Same snapshot = same output |
| SRS-008 | Validation & preview snapshots | 004,007 | Batch conflict tests |
| SRS-009 | Metadata registry + provider contract | 002 | Provider contract tests |
| SRS-010 | ExifTool read-only adapter | 009 | Image/audio fixture tests |
| SRS-011 | ffprobe adapter | 009 | Video/audio fixture tests |
| SRS-012 | PDF/Office providers | 009 | Document fixture tests |
| SRS-013 | Metadata requirement planner/cache | 008–012 | Cache invalidation benchmark |
| SRS-014 | Metadata Explorer/Rule Builder UI | 005,013 | Lookup+token+preview E2E |
| SRS-015 | CSV/XLSX/XLS adapters | 002 | Encoding/leading-zero tests |
| SRS-016 | Mapping resolver + UI + exports | 005,015,008 | Ambiguous/no-match tests |
| SRS-017 | File operation DAG planner | 008 | Cycle/parent-child tests |
| SRS-018 | Journal + executor same-volume | 003,017 | Crash boundary tests |
| SRS-019 | Copy/move cross-volume verify | 018 | Source never lost on failure |
| SRS-020 | History/Undo/Recovery Inspector | 018,019,005 | Stale/changed files tests |
| SRS-021 | Preset import/export/migration | 006,005 | Schema compatible |
| SRS-022 | CLI + Explorer integration | 018,005 | Same engine, no bypass |
| SRS-023 | Installer/portable + licenses | 022,010–012,015 | Offline machine smoke |
| SRS-024 | Performance, accessibility, security | All | Benchmark and gates |

**Issue discipline:** mỗi issue cập nhật `current-work.md`, add tests và docs liên quan; không refactor unrelated modules; Codex chỉ giải quyết một issue/mốc cụ thể theo chỉ định. Mọi thay đổi affecting contract cần ADR, migration plan và regression tests.

---

# K. Điều kiện release và rủi ro mở

## K1. Không được release khi

- Metadata cho ảnh/audio/video/PDF/Office vẫn chỉ mock hoặc hardcoded.
- Excel/CSV mapping chỉ ghép basename mà không xử lý ambiguous, duplicate, leading zeros.
- Executor trực tiếp đổi tên từng row mà không có preflight batch + journal + recovery.
- Undo có thể ghi đè bất kỳ file nào đã bị chỉnh sửa sau operation.
- Không có test crash giữa các step; file copy qua volume không được verify/ghi trạng thái rõ.
- UI chỉ thực hiện được thao tác demo trên 3 file cố định, không dùng với file thật.
- Installer/portable cần runtime hoặc tool ngoài nhưng không rõ yêu cầu; đóng gói dependency sai license.

## K2. Open design decisions phải giải quyết trước khi coding từng phần

| ADR | Quyết định cần chốt | Đề xuất ban đầu |
|---|---|---|
| ADR-001 | WPF theme toolkit và controls | Chọn sau spike hiệu năng DataGrid |
| ADR-002 | ExifTool process-per-file hay persistent session | Prototype + benchmark, bounded worker pool |
| ADR-003 | PDF parser license/permission | Chọn read-only, an toàn file lỗi, license rõ |
| ADR-004 | `.xls` legacy import adapter | Chọn sau test fixture xls text/number/formatted |
| ADR-005 | Same-volume operation semantics | Document theo filesystem/API thực tế |
| ADR-006 | Undo retention, journal durability | Mặc định giữ 90 ngày, cấu hình được; policy cần nghiệm thu |
| ADR-007 | Windows 11 Explorer integration | Nghiên cứu shell API/package identity; installer vs portable |
| ADR-008 | Timestamp, GPS privacy settings | Explicit per-user policy, không ghi giá trị GPS vào log |

## K3. Tài liệu tham khảo để xác minh khi triển khai

- Microsoft .NET Support Policy: https://dotnet.microsoft.com/en-us/platform/support/policy
- WPF performance: https://learn.microsoft.com/en-us/dotnet/desktop/wpf/advanced/optimizing-performance-controls
- Microsoft `File.Move` semantics: https://learn.microsoft.com/en-us/dotnet/api/system.io.file.move
- Windows long paths: https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation
- FFprobe documentation: https://ffmpeg.org/ffprobe.html
- ExifTool official site: https://exiftool.org/ (kiểm tra bản quyền và binary ở giai đoạn build)
- ClosedXML repository: https://github.com/ClosedXML/ClosedXML (chỉ `.xlsx/.xlsm`, không dùng làm parser `.xls`)
- CsvHelper repository: https://github.com/JoshClose/CsvHelper (kiểm tra phiên bản/license khi pin dependency)

---

# L. Prompt khởi động cho Codex (copy nguyên đoạn)

```text
Bạn là kỹ sư trưởng của dự án Smart Rename Studio: ứng dụng Windows Desktop
C#/.NET 10/WPF hoạt động offline, triển khai đồng thời toàn bộ phạm vi V1+V2.

Tài liệu nguồn của nhiệm vụ:
- docs/product/functional-spec-v0.2.md
- docs/product/technical-spec-v0.3.md
- AGENTS.md
- docs/work-tracking/roadmap.md
- docs/work-tracking/current-work.md

Nguyên tắc bất biến:
1. Đọc kỹ các tài liệu trên trước khi chỉnh sửa mã.
2. Metadata đa định dạng (image/audio/video/PDF/Office) là phân hệ CORE,
   không được chuyển sang một bản phát hành sau.
3. Preview/Execute phải dùng một rule evaluator xác định; không ghi đè
   mặc định; không thực hiện file mutations trước khi validate.
4. File operations có durable journal, inspect/recovery/undo an toàn;
   không khẳng định atomic toàn batch.
5. Excel/CSV cần mapping chính xác, xử lý ambiguous và leading zero.
6. Không dùng dữ liệu mock để báo một chức năng production đã hoàn thành.
7. Mỗi tác vụ phải có unit/contract/integration tests tương ứng và
   cập nhật tài liệu.
8. Không tự mở rộng scope hoặc refactor ngoài nhiệm vụ.

Nhiệm vụ đầu tiên: thực hiện SRS-001 và SRS-002.
- Khởi tạo solution theo sơ đồ trong v0.3.
- Cấu hình build, central package management, test project, CI Windows.
- Tạo domain immutable models, contracts nền tảng, structured errors.
- Tạo docs/architecture/ với dependency rules.
- Không bắt đầu viết File.Move executor hay metadata logic giả khi
  contracts và unit tests chưa ổn.

Đầu ra yêu cầu:
- Danh sách file mới/sửa;
- Các quyết định kỹ thuật và phần còn mở;
- Kết quả build/test thực tế (không suy đoán);
- Tiêu chí nghiệm thu đã đạt và bước tiếp theo.
```

---

# M. Kết luận kỹ thuật

Smart Rename Studio không chỉ là công cụ `replace filename`. Sản phẩm là một **file-operation planning system** kết hợp **typed metadata normalization + deterministic rule language + spreadsheet mapping + safety/recovery journal**, được diễn đạt qua UI Windows dễ dùng.

Tài liệu v0.3 xác định cấu trúc dự án, hợp đồng module, yêu cầu an toàn, kiểm thử, backlog và prompt bắt đầu coding. **Chưa có ứng dụng production được lập trình** từ tài liệu này; cần triển khai/kiểm thử tuần tự các mốc M0–M7 trước khi phát hành hợp nhất.
