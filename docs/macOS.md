# macOS판

1.2.0부터 같은 소스로 macOS판도 제공합니다. 기능은 Windows판과 같고, 차이는 아래와 같습니다.

| 기능 | macOS판 |
|---|---|
| 단축키 | Windows의 `Ctrl`·`Alt`·`Shift`는 Mac의 `⌃ Control`·`⌥ Option`·`⇧ Shift`입니다. 단축키 설정 창에서는 `⌘ Command` 조합도 쓸 수 있습니다 |
| 캡처, 돋보기, 전체 화면 확대, 화면 공유 | **시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹화**에서 Inkboard를 허용해야 합니다 |
| 알림 영역 아이콘 | 메뉴 막대에 나옵니다 |
| 텍스트 입력 | 글자를 입력하는 동안 Inkboard가 앞으로 나오고, 입력을 마치면 원래 앱으로 돌아갑니다 |
| 내장 PDF 뷰어 | macOS 내장 PDF 엔진으로 그립니다. 전체 화면은 `F5`·`F11`·`⌃⌘F`·두 번 클릭, 열기는 `⌘O`입니다 |

macOS 설정은 `~/Library/Application Support/Inkboard`에, 캡처는 `~/Pictures/Inkboard`에 저장됩니다.
공증되지 않은 앱이라 처음 열 때 차단될 수 있습니다. 그러면 **시스템 설정 → 개인정보 보호 및 보안**의 아래쪽에서 **그래도 열기**를 누르세요(macOS 14는 Finder에서 Control-클릭 → **열기**).
