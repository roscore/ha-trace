# ha-trace · 홈어시스턴트 “누가 켰지?” 추적기

![ha-trace 화면: 거실 조명 켜기/끄기 충돌과 원인 사슬](docs/screenshot.png)

조명이 켜진 시점의 점을 누르면 기록에 남은 원인과 자동화의 트리거, 조건 결과, 실행 동작을 볼 수 있습니다. Rust와 WebAssembly로 만들었으며 한국어와 영어를 지원합니다. 처음에는 가상의 **싸움+루프 샘플**이 열립니다. 상단 메뉴에서 정상 샘플로 전환할 수 있습니다.

## 파일 준비

같은 기간에 해당하는 자료를 준비하면 연결할 수 있는 단서가 늘어납니다. 홈어시스턴트 버전과 언어에 따라 메뉴 이름이 다를 수 있습니다.

1. **자동화 YAML**은 자동화 편집기에서 YAML 편집 화면을 열어 복사하거나 직접 관리하는 `automations.yaml`의 사본을 사용합니다. 단일 자동화와 목록을 모두 읽습니다.
2. **추적 JSON**은 설정 → 자동화 및 장면에서 자동화를 열고 추적 화면에서 원하는 실행을 선택합니다. 더보기 메뉴에서 추적 다운로드를 선택합니다. 여러 다운로드 파일이나 추적 객체의 배열도 가능합니다.
3. **로그북과 기록 JSON**은 활동 또는 기록 화면에서 엔티티와 시간을 확인한 뒤 JSON 내보내기가 지원되면 해당 자료를 저장합니다. 또는 인증된 REST 클라이언트에서 `GET /api/logbook/<시작시각>?end_time=<종료시각>` 또는 `GET /api/history/period/<시작시각>?end_time=<종료시각>`의 **응답 본문만** 저장합니다. ISO 8601 시각을 사용하고 문맥 필드가 생략되는 축약 응답은 피하세요. 인증 정보나 요청 헤더를 파일에 넣지 마세요.

## 사용법

- **파일 추가** 또는 끌어다 놓기로 여러 파일을 엽니다. 첫 입력은 샘플을 대체하며 이후 입력은 합쳐집니다. 파일명 옆 ×로 제외할 수 있습니다. 오류 표시를 누르면 위치와 파서 메시지가 나옵니다. 다른 파일은 유지됩니다.
- 시간은 브라우저의 현지 시각입니다. 오프셋이 없는 입력은 UTC로 해석합니다. 휠이나 두 손가락으로 확대하고 드래그로 이동합니다. 행이 많으면 왼쪽 이름 위에서 휠을 돌리거나 세로로 드래그합니다. 전체 보기로 초기화합니다. 휴대폰에서는 아래 패널의 손잡이를 누르거나 끕니다.
- **문제**에서 항목을 누르면 해당 변경이나 실행으로 이동합니다. 정적 순환처럼 시각이 없는 경우 매트릭스를 엽니다. 추적만 있고 상태 기록이 없으면 실행 시각을 표시합니다.
- **매트릭스**는 YAML만으로도 동작합니다. R은 트리거 또는 조건에서 읽는 대상, W는 동작 대상, RW는 둘 다입니다. 호출한 장면과 스크립트도 표시합니다. 영역과 기기는 개별 엔티티로 풀지 않습니다.
- **내보내기**에서 현재 언어의 보고서를 복사하거나 변경 내역, 원인, 감지 항목을 담은 UTF-8 CSV를 저장합니다. CSV 시각은 UTC이며 수식으로 해석될 수 있는 값 앞에는 작은따옴표를 붙입니다. 클립보드 복사는 보안 컨텍스트와 브라우저 권한이 필요합니다.

## 판정 기준과 한계

로그북과 기록의 문맥 ID를 추적 실행과 대조합니다. 직접 명시된 자동화, 스크립트, 장면, 서비스, 사용자 단서와 부모 문맥을 이용합니다. 사용자 ID는 앞 8자만 표시합니다. 추적의 단계별 변수와 결과, 일치하는 YAML 설정을 이용해 설명합니다. 시각만 가까운 동작을 원인으로 추정하지 않습니다. 연결할 단서가 없으면 **알 수 없음**입니다. 서비스 호출만으로 상태 변경을 만들지 않습니다.

| 항목 | 기준 |
| --- | --- |
| 자동화 충돌 | 같은 엔티티에서 서로 다른 자동화가 60초 이내에 연속으로 반대 상태(on/off)를 만들면 주의, 같은 쌍이 2회 이상이면 문제 |
| 반복 실행 | YAML 동작 대상과 트리거 대상이 이어져 순환하면 주의, 서로 다른 실행의 부모 문맥에서 같은 자동화로 돌아오면 문제 |
| 조건 중단 | 실패한 조건 경로와 설명을 표시합니다. 같은 자동화에서 3회 이상이면 주의 |
| 단일 모드 | 중복 실행 거부 기록이나 single 모드의 실행 구간 중첩이 있으면 주의 |
| 잦은 실행 | 이동 구간 5분 안에 10회 이상이면 주의, 30회 이상이면 문제. 명시적으로 거부된 중복 실행은 제외 |

설정에서 충돌 간격, 실행 횟수와 집계 시간을 조절합니다. 가장 높은 심각도가 전체 판정입니다. 정상은 입력 자료에서 주의나 문제를 찾지 못했다는 뜻입니다. 일부 기록 누락, 시간 정밀도 차이, 동적 템플릿, 조건 분기, 영역과 기기 매핑 때문에 실제 동작과 다를 수 있습니다. 정적 순환은 실행 증거가 아닙니다. 실행 종료 시각이 없으면 시간 중첩을 확인할 수 없습니다. 사용자 태그는 문자열로 보존하고 비밀 값이나 외부 참조를 열지 않습니다.

## 개인정보와 실행

앱 파일을 불러온 뒤 분석은 브라우저 메모리에서만 진행합니다. 서버 전송, 외부 글꼴, 분석 도구, 계정 연결은 없습니다. 새로고침하면 가져온 자료가 사라집니다. 복사하거나 저장한 자료에는 엔티티 이름과 실행 정보가 남을 수 있으므로 공유 전 확인하세요.

Rust stable, `wasm32-unknown-unknown` 대상과 Trunk가 필요합니다. `cargo test`로 테스트하고 `trunk build --release`로 빌드합니다. 정적 서버의 `/ha-trace/` 경로에 `dist` 내용을 연결하세요. `bash tools/privacy_check.sh`는 Git이 추적하는 파일을 검사합니다. MIT 라이선스입니다.

---

# ha-trace · Home Assistant cause tracer

Select a timeline marker to see what changed and inspect the recorded trigger, condition results and actions. The first view uses a fictional conflict and loop. Switch to the healthy sample from the menu or choose EN for English.

## Collect and load exports

Use overlapping time periods. Home Assistant menu names and export options vary by version.

1. Copy a single automation from the editor's YAML view or use a copy of `automations.yaml`. Lists are supported.
2. Under Settings → Automations & scenes, open an automation, select the relevant run in Traces and use **Download trace** in the overflow menu. Individual downloads and arrays of traces work.
3. Check the entity and time range in Activity or History. Save JSON if offered, or use an authenticated REST client to save just the response body of `GET /api/logbook/<start>?end_time=<end>` or `GET /api/history/period/<start>?end_time=<end>`. Use ISO 8601 times. Keep full context fields and omit request headers and credentials.

Drop several files anywhere or select **Add files**. The first batch replaces the sample. Subsequent files merge by content. Remove a file with ×. Select an error chip for the line, column when available and parser details. Other files remain loaded.

Wheel or pinch to zoom, drag to pan, and scroll over lane names or drag vertically for more rows. Fit all resets the view. Times use the browser's local zone. Missing offsets are treated as UTC. On phones, drag or tap the sheet handle. Findings focus the change or run. A static cycle without a timestamp opens the matrix. When only run times are available, the timeline shows runs.

The YAML matrix shows trigger and condition reads (R), action writes (W) and both (RW). It includes called scripts and scenes. Device and area targets stay unexpanded. Export copies a localized report or downloads a UTF-8 CSV of changes, causes and findings with UTC times. Formula-like cells get a leading apostrophe. Clipboard access requires permission and a secure context.

## Evidence and thresholds

The app matches context IDs to trace runs and follows parent links. It uses explicit automation, script, scene, service and user evidence, showing only the first eight user ID characters. Step variables, results and matching configuration describe the run. Timing alone cannot establish causality. Missing evidence yields **Unknown**. A service call alone does not establish a state change.

- **Conflicts** count consecutive opposite on/off changes on one entity by distinct automations within 60 seconds. One occurrence is a caution, two or more for the same pair are a problem.
- **Loops** in the YAML action-to-trigger graph are cautions. A parent chain returning to the same automation in a different run is a problem.
- **Blocked runs** include the failed condition path and available description. Three or more for an automation raise a caution.
- **Single mode** rejections or overlapping execution intervals raise a caution.
- **Frequent runs** raise a caution at 10 runs in a sliding five-minute window and a problem at three times the threshold. Explicit single-mode rejections are excluded.

Settings adjust the conflict window, run count and duration. The highest severity wins. Normal means no warnings were found in the supplied evidence. Missing records, time precision, templates, branches and unresolved targets can affect results. Static cycles may never run. Overlaps require a recorded end time. Custom YAML tags stay opaque. Includes and secrets are never resolved.

## Privacy and building

After loading the app assets, processing stays in browser memory. No uploads, account connection, external fonts, analytics or runtime network requests. Reloading clears imports. Review reports and CSV files for identifying details before sharing.

Use stable Rust, the `wasm32-unknown-unknown` target and Trunk. Run `cargo test`, `trunk build --release` and `bash tools/privacy_check.sh`. Serve the contents of `dist` under `/ha-trace/`. The privacy check scans Git-tracked files. Licensed under MIT.
