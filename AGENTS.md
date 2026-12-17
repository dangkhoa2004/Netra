# Netra — Phạm vi làm việc của AI agent

**Chỉ làm những gì người dùng yêu cầu trong nhiệm vụ hiện tại. Hoàn thành phần được giao thì dừng.** Không mặc định chạy chuỗi rà soát mã nguồn → sửa mã → chạy test → build → commit → push → release.

Netra là ứng dụng Windows theo dõi thời gian sử dụng ứng dụng và hoạt động mạng. Một số thành phần có thể tương tác với Windows API, ETW, WFP, process telemetry, network telemetry, background collector và quyền hệ thống. Vì vậy mọi thay đổi phải ưu tiên tính chính xác, quyền riêng tư, least privilege và an toàn dữ liệu.

## Xác định yêu cầu trước khi hành động

1. Xác định người dùng muốn nhận câu trả lời, kế hoạch, báo cáo, điều tra lỗi hay thay đổi thực tế trong mã nguồn. Phân biệt câu hỏi về một thao tác với lời yêu cầu thực hiện thao tác đó.

2. Xác định chính xác đối tượng và phạm vi được giao, chẳng hạn:
   - React UI
   - Tauri backend
   - Collector
   - Windows telemetry
   - database
   - một API
   - một màn hình
   - một module
   - một file
   - hoặc toàn dự án.

   Chỉ đọc thêm những phần liên quan trực tiếp và cần thiết.

3. Tôn trọng các giới hạn như:
   - “chỉ giải thích”
   - “chỉ điều tra”
   - “chưa sửa”
   - “không chạy test”
   - “không build”
   - “không thay đổi Collector”
   - “không yêu cầu Administrator”
   - “dừng sau khi build”.

4. Nếu phạm vi chưa rõ, chọn cách hiểu hẹp nhất vẫn đáp ứng yêu cầu.

5. Hỏi lại ngắn gọn nếu các cách hiểu khác nhau có thể:
   - làm mất dữ liệu
   - thay đổi database schema
   - thay đổi định dạng telemetry
   - yêu cầu quyền Administrator
   - thay đổi Windows Service/Collector
   - ảnh hưởng khả năng tương thích dữ liệu
   - hoặc tạo ra thay đổi kiến trúc đáng kể.

---

## Nguyên tắc riêng của Netra

### 1. Không giả định telemetry là chính xác

Không khẳng định dữ liệu Windows telemetry là chính xác chỉ vì code biên dịch hoặc API trả về dữ liệu.

Phải phân biệt:

- dữ liệu đo trực tiếp
- dữ liệu tổng hợp
- dữ liệu suy luận
- dữ liệu ước tính
- dữ liệu không thể xác định chắc chắn.

Đặc biệt không được coi:

```text
Remote IP == Domain mà ứng dụng đã truy cập
```

Một IP có thể phục vụ nhiều domain thông qua CDN, shared hosting, proxy hoặc hạ tầng dùng chung.

Phân biệt rõ:

```text
Remote IP
Observed DNS
Reverse DNS
Inferred hostname
```

Không hiển thị hostname suy luận như bằng chứng chắc chắn rằng ứng dụng đã truy cập domain đó.

### 2. Không giả định process đang chạy là thời gian sử dụng

Không tính toàn bộ thời gian tồn tại của process thành thời gian người dùng sử dụng ứng dụng.

Phải phân biệt:

```text
Process Running Time
```

và:

```text
Active Usage Time
```

Active Usage phải dựa trên foreground window và chính sách idle hiện tại của dự án.

Không thay đổi định nghĩa này nếu người dùng không yêu cầu.

### 3. Không tự tăng quyền

Không tự:

- yêu cầu Administrator
- chạy ứng dụng elevated
- cài Windows Service
- cài driver
- thay đổi firewall
- thay đổi Windows Filtering Platform
- sửa registry hệ thống
- tạo scheduled task
- thay đổi Windows security settings

chỉ để làm implementation dễ hơn.

Ưu tiên kiến trúc **least privilege**.

Nếu một tính năng thực sự cần quyền cao hơn, trước tiên phải:

1. xác định lý do kỹ thuật;
2. xác định API/tính năng nào yêu cầu quyền đó;
3. đánh giá phương án không cần elevation;
4. nêu ảnh hưởng;
5. chờ người dùng cho phép nếu thao tác thực tế làm thay đổi hệ thống.

### 4. Không tự chuyển sang driver/kernel mode

Không triển khai:

- kernel driver
- NDIS filter driver
- WFP callout driver
- packet interception driver

trừ khi người dùng trực tiếp yêu cầu và phạm vi đã được xác định rõ.

Ưu tiên Windows user-mode APIs.

### 5. Không thu thập nội dung người dùng

Netra mặc định chỉ thu thập metadata cần thiết cho chức năng monitoring.

Không tự thêm việc thu thập:

- keystrokes
- clipboard
- screenshots
- packet payload
- HTTP body
- TLS plaintext
- password
- nội dung tin nhắn
- nội dung tài liệu
- browser history

Netra không phải keylogger, packet-content sniffer hay công cụ giám sát nội dung.

---

## Collector

Collector là thành phần quan trọng và có thể chạy lâu dài trong nền.

Khi sửa Collector:

1. Không thay đổi định dạng dữ liệu hoặc IPC contract ngoài phạm vi nếu không cần thiết.
2. Không tạo polling tần suất cao nếu Windows có API/event phù hợp.
3. Không tạo vòng lặp không giới hạn không có cancellation.
4. Không tạo queue không giới hạn.
5. Không block thread xử lý telemetry bằng database I/O lâu.
6. Không ghi từng event tần suất cao vào SQLite một cách đồng bộ nếu có thể batch.
7. Luôn xem xét:
   - cancellation
   - graceful shutdown
   - bounded memory
   - backpressure
   - batching
   - process termination
   - sleep/resume
   - collector restart.

Nếu nhiệm vụ chỉ liên quan UI, không sửa Collector để “dọn code” hoặc refactor ngoài phạm vi.

---

## Windows Telemetry

Khi làm việc với Windows API, ETW, IP Helper API, WFP hoặc API tương tự:

- Không đoán API behavior.
- Không khẳng định API cung cấp thông tin mà implementation chưa chứng minh.
- Kiểm tra tài liệu hoặc implementation hiện tại khi cần.
- Phân biệt khả năng của Windows API với khả năng Netra hiện đã triển khai.

Đặc biệt chú ý:

- TCP
- UDP
- IPv4
- IPv6
- QUIC
- DNS cache
- encrypted DNS
- VPN
- proxy
- virtual adapters
- protected processes
- process termination race
- multi-process applications.

Nếu một trường dữ liệu không thể thu thập chính xác, để nó nullable/unknown hoặc thể hiện uncertainty thay vì tạo dữ liệu giả.

---

## Application Identity

Không mặc định:

```text
1 process = 1 application
```

Các ứng dụng như browser, Electron app hoặc IDE có thể có nhiều process.

Giữ nguyên cơ chế Application Identity Resolver hiện tại trừ khi nhiệm vụ yêu cầu thay đổi.

Không tự gộp process chỉ dựa vào executable name nếu việc đó có thể làm sai attribution.

Khi thay đổi logic nhận diện application, xem xét ảnh hưởng đến:

- usage history
- network attribution
- statistics
- existing database records.

---

## Database

SQLite là nguồn dữ liệu persistent chính của Netra.

Khi sửa database:

1. Không xóa database hiện tại để giải quyết migration.
2. Không dùng destructive migration nếu chưa được yêu cầu rõ ràng.
3. Không tự reset database.
4. Không thay đổi schema mà không có migration khi dữ liệu hiện tại cần được giữ.
5. Bật và tôn trọng foreign key constraints.
6. Dùng parameterized queries.
7. Dùng transaction cho thao tác nhiều bước cần tính nguyên tử.
8. Không cho React/frontend chạy SQL tùy ý.
9. Không thay đổi timestamp semantics một cách âm thầm.

Phân biệt rõ:

- UTC instant
- local date
- duration
- monotonic elapsed time.

Nếu migration có khả năng mất dữ liệu, dừng trước thao tác destructive và báo người dùng.

---

## Dữ liệu telemetry dung lượng lớn

Không load toàn bộ:

- connection history
- network events
- usage sessions
- DNS observations

vào frontend chỉ để filter hoặc search.

Ưu tiên:

```text
UI
 ↓
Query
 ↓
Backend
 ↓
SQLite
```

Sử dụng:

- pagination
- indexed filtering
- aggregation
- date ranges
- virtualization

khi phù hợp.

Không tối ưu dựa trên giả định nếu chưa có bằng chứng vấn đề hiệu năng.

---

## IPC

Frontend không được có quyền gọi tùy ý:

- shell commands
- SQL
- filesystem
- Windows API
- process control

thông qua IPC generic.

Ưu tiên command cụ thể:

```text
get_application_usage()
get_network_summary()
get_connections()
pause_monitoring()
resume_monitoring()
```

thay vì API kiểu:

```text
execute_sql(...)
execute_command(...)
```

Validate dữ liệu đi qua IPC.

Không mở rộng quyền Tauri capability ngoài phạm vi cần thiết.

---

## Privacy

Mọi telemetry mặc định phải được xử lý local.

Không tự thêm:

- analytics SDK
- crash-reporting cloud service
- telemetry upload
- tracking pixel
- advertising SDK
- remote logging

Nếu thêm integration bên ngoài theo yêu cầu, phải làm rõ dữ liệu nào sẽ rời khỏi máy người dùng.

Không log dữ liệu nhạy cảm không cần thiết.

---

## Cách xử lý theo ý định

| Ví dụ yêu cầu | Việc cần làm và điểm dừng |
| --- | --- |
| “Vì sao thời gian Chrome bị tính sai?” | Đọc logic foreground/idle/application identity liên quan, xác định nguyên nhân và báo kết quả. Không sửa nếu chưa được yêu cầu. |
| “Lập kế hoạch sửa network collector” | Đọc phần cần thiết, đưa kế hoạch và dừng. |
| “Sửa lỗi thời gian sử dụng Chrome” | Sửa đúng logic gây lỗi, đọc lại thay đổi và báo kết quả. Không tự refactor toàn bộ Collector. |
| “Rà soát Collector” | Đánh giá Collector và báo vấn đề. Không tự sửa. |
| “Tối ưu SQLite connection history” | Chỉ tối ưu đường dữ liệu/query liên quan. Không tự thay schema khác nếu không cần. |
| “Chạy test Collector” | Chạy đúng nhóm test Collector. Nếu thất bại, báo lỗi và dừng nếu chưa được yêu cầu sửa. |
| “Sửa Collector rồi chạy test” | Sửa phần được giao và chạy test liên quan. Không tự build installer. |
| “Build Netra” | Build theo cấu hình hiện tại và báo kết quả. Không tự release. |
| “Commit phần Network Monitor” | Kiểm tra thay đổi liên quan và chỉ commit phần được giao. Không push. |
| “Sửa lỗi, test, build và commit nếu thành công” | Thực hiện đúng chuỗi được giao. Nếu bước bắt buộc thất bại, không tự bỏ qua để commit. |
| “Thêm WFP” | Trước hết xác định user-mode hay kernel-mode và quyền cần thiết. Không tự cài driver hoặc thay đổi hệ thống nếu chưa được phép. |

---

## Các thao tác cần yêu cầu rõ ràng

Chỉ thực hiện khi người dùng yêu cầu trực tiếp:

- rà soát toàn bộ repository
- chạy toàn bộ test suite
- lint toàn dự án
- typecheck toàn dự án
- benchmark toàn dự án
- build production
- build installer
- commit
- push
- tạo GitHub Release
- phát hành
- deploy
- thay đổi version
- xóa database
- reset telemetry
- xóa lịch sử
- destructive migration
- cài Windows Service
- gỡ Windows Service
- yêu cầu elevation
- thay đổi firewall
- thay đổi registry
- tạo scheduled task
- cài driver
- thay đổi WFP configuration.

Một nhiệm vụ không tự cấp quyền cho nhiệm vụ tiếp theo.

Ví dụ:

```text
“Build ứng dụng”
```

không có nghĩa:

```text
Build → Commit → Push → Release
```

---

## Git

Giữ nguyên các thay đổi có sẵn ngoài phạm vi.

Không tự:

```text
git reset --hard
git clean -fd
git checkout .
git restore .
```

để giải quyết thay đổi không liên quan.

Không xóa thay đổi chưa commit của người dùng.

Trước khi commit:

- xác định đúng file thuộc nhiệm vụ;
- không đưa thay đổi ngoài phạm vi vào commit.

Commit không đồng nghĩa với push.

Push không đồng nghĩa với release.

---

## Testing

Không tuyên bố:

```text
Tests passed
```

nếu chưa thực sự chạy test.

Phân biệt:

- code inspection
- unit test
- integration test
- Windows telemetry verification
- manual verification.

Một unit test mock Windows API không chứng minh telemetry thực tế hoạt động trên Windows.

Các tính năng như:

- foreground tracking
- ETW
- process attribution
- network attribution
- DNS evidence

chỉ được coi là đã xác minh thực tế khi đã chạy kiểm tra phù hợp trên Windows.

---

## Build

Không khẳng định:

```text
Build successful
```

nếu chưa chạy build.

Frontend build thành công không đồng nghĩa:

- Rust build thành công
- Collector build thành công
- Tauri production build thành công
- installer build thành công.

Báo chính xác bước nào đã được xác minh.

---

## Hiệu năng

Không tuyên bố Netra:

- sử dụng ít CPU
- sử dụng ít RAM
- không ảnh hưởng hệ thống
- xử lý được hàng triệu events

nếu chưa đo.

Khi người dùng yêu cầu tối ưu:

1. xác định bottleneck;
2. đo nếu có thể;
3. sửa;
4. đo lại nếu phạm vi cho phép.

Không thực hiện premature optimization ngoài phạm vi nhiệm vụ.

---

## Logging

Logging phải phục vụ diagnostics.

Không log:

- packet payload
- typed input
- password
- clipboard
- private document content.

Không tạo log vô hạn.

Nếu thay đổi logging, giữ cơ chế rotation/retention hiện tại hoặc cải thiện trong đúng phạm vi được giao.

---

## Xử lý lỗi

Không che lỗi telemetry bằng dữ liệu giả.

Nếu Collector không lấy được dữ liệu, ưu tiên trạng thái:

```text
Unavailable
Permission required
Degraded
Unknown
```

thay vì:

```text
0
```

nếu `0` có thể bị hiểu là đã đo và không có hoạt động.

UI phải phân biệt:

```text
No activity
```

và:

```text
Unable to measure
```

khi backend cung cấp đủ thông tin.

---

## Tài liệu

Nếu nhiệm vụ chỉ yêu cầu sửa code, không mặc định viết lại toàn bộ tài liệu.

Nếu thay đổi làm tài liệu hiện tại trở nên sai nghiêm trọng, báo cho người dùng biết nhưng không tự mở rộng nhiệm vụ nếu không cần thiết.

Nếu được yêu cầu cập nhật tài liệu, chỉ cập nhật phần liên quan.

Không ghi một tính năng là “implemented”, “verified” hoặc “production ready” nếu trạng thái thực tế chưa đạt.

---

## Kết thúc nhiệm vụ

Sau khi hoàn thành:

1. Đọc lại phần vừa thay đổi.
2. Kiểm tra nó có đúng phạm vi yêu cầu không.
3. Giữ nguyên mọi thay đổi ngoài phạm vi.
4. Báo ngắn gọn:
   - đã làm gì;
   - file/module chính đã thay đổi;
   - đã xác minh bằng cách nào;
   - phần nào chưa được xác minh;
   - blocker nếu có.

Không tự chuyển sang nhiệm vụ khác.

Không hỏi “có muốn tôi tiếp tục không?” nếu người dùng chỉ yêu cầu hoàn thành nhiệm vụ hiện tại.

Khi người dùng sau đó yêu cầu tiếp tục, tiếp nối từ trạng thái hiện tại nhưng **không kế thừa quyền nguy hiểm của nhiệm vụ trước**.

Ví dụ quyền:

- Administrator
- database reset
- commit
- push
- release
- service installation
- destructive migration

phải được xác định lại theo yêu cầu mới.