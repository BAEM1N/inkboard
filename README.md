<p align="center">
  <img src="assets/inkboard_256.png" width="96" alt="Inkboard">
</p>

<h1 align="center">Inkboard</h1>

<p align="center">PPT, PDF, 브라우저 등 어떤 화면 위에서든 펜으로 쓰는 강의·발표용 판서 앱</p>

<p align="center">
  <a href="https://github.com/BAEM1N/inkboard/releases/latest">다운로드</a> ·
  <a href="docs/Home.md">사용 설명서</a> ·
  <a href="docs/기능-데모.md">기능 데모</a> ·
  <a href="docs/단축키.md">단축키</a> ·
  <a href="docs/변경-사항.md">변경 사항</a> ·
  <a href="docs/Demo-in-English.md">English demo</a>
</p>

<p align="center">
  <a href="docs/기능-데모.md"><img src="docs/demo/inkboard-demo-ko.gif" alt="RAG와 Agent 강의에서 Inkboard 기능을 차례로 쓰는 데모"></a>
</p>

## 할 수 있는 일

- **화면 위 판서**: 펜, 형광펜, 도형, [마크다운과 수식](docs/글자와-수식.md)을 쓸 수 있는 글자. 펜 태블릿을 지원하고 손바닥 터치는 무시합니다.
- **발표 도구**: [스포트라이트, 돋보기, 화면 확대, 전체화면 시계와 타이머](docs/발표-도구.md)
- **PDF 필기**: [쪽마다 판서를 자동으로 저장합니다](docs/PDF-필기.md). 원본 PDF는 바꾸지 않고, 판서를 담은 PDF를 따로 만들 수 있습니다.
- **화면 공유**: 같은 망에 있는 사람이 [브라우저로 판서 화면을 봅니다](docs/화면-공유.md).
- **캡처**: 전체 화면이나 고른 영역을 PNG로, [판서 과정을 GIF로](docs/캡처와-GIF.md) 저장합니다.

## 툴바

<img src="docs/inkboard-toolbar.png" width="300" align="right" alt="버튼마다 이름을 붙인 Inkboard 툴바">

앱을 실행하면 화면 오른쪽에 툴바가 나타납니다. 작은 삼각형이 있는 버튼에 마우스를 올리면 도구를 고르는 메뉴가 열립니다.

1. **펜**을 고르고 화면에 씁니다.
2. **커서**를 누르면 판서를 남겨 둔 채 아래 프로그램을 조작합니다.
3. **카메라**를 누르면 화면을 PNG로 저장하고 클립보드에 복사합니다.
4. **⋯**에서 PDF 열기, 글꼴, 단축키, 화면 공유를 설정합니다.

버튼과 설정 항목은 [툴바와 설정](docs/툴바와-설정.md)에 모두 있습니다.

<br clear="right">

## PDF에 쓰기

툴바의 **⋯ → PDF 열기**로 PDF를 열고 그 위에 바로 씁니다.

<img src="docs/inkboard-pdf.png" alt="PDF를 열고 형광펜과 펜으로 판서한 화면">

쪽을 넘기면 그 쪽의 판서로 바뀌고, 돌아오면 쓰던 판서가 다시 나옵니다.

<img src="docs/inkboard-pdf-pages.png" alt="1쪽과 2쪽에 서로 다른 판서가 있는 화면">

PDF를 보면서 스포트라이트로 한 곳만 밝히거나, 시계와 타이머를 띄울 수 있습니다.

| 스포트라이트 | 타이머 |
|:---:|:---:|
| <img src="docs/inkboard-spotlight.png" alt="스포트라이트로 식만 밝힌 PDF 화면"> | <img src="docs/inkboard-timer.png" alt="5분으로 맞춘 전체화면 타이머"> |

자세한 사용법은 [PDF 필기](docs/PDF-필기.md)와 [발표 도구](docs/발표-도구.md)에 있습니다.

## 다운로드

| | 파일 | 필요한 환경 |
|---|---|---|
| Windows 설치형 | [Inkboard_Setup_1.4.0.exe](https://github.com/BAEM1N/inkboard/releases/download/v1.4.0/Inkboard_Setup_1.4.0.exe) | Windows 10(2004 이상)·11 64비트 |
| Windows 포터블 | [Inkboard_Portable_1.4.0.exe](https://github.com/BAEM1N/inkboard/releases/download/v1.4.0/Inkboard_Portable_1.4.0.exe) | 위와 같음, 설치 없이 실행 |
| macOS | [Inkboard_macOS_1.4.0.zip](https://github.com/BAEM1N/inkboard/releases/download/v1.4.0/Inkboard_macOS_1.4.0.zip) | macOS 14 이상 |

이전 버전이 있으면 설치형을 그대로 실행하세요. 설정과 PDF 판서는 남습니다. 처음 열 때 나오는 보안 경고와 파일 확인 방법은 [시작하기](docs/시작하기.md)에 있습니다.

## 개발

[빌드 방법](docs/빌드.md)과 [코드 안내](docs/ARCHITECTURE.md)를 보세요.

## 라이선스

- 코드: [MIT](LICENSE)
- [Monoplex KR](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1
- [Inkboard UI](assets/fonts/LICENSE.md) 글꼴: SIL Open Font License 1.1 (IBM Plex Sans KR에서 설정에 쓰는 글자만 뽑은 것)
- [Lucide](https://lucide.dev) 아이콘: ISC License (앱과 이 문서의 아이콘)
- 앱에 들어 있는 라이브러리의 고지: [THIRD_PARTY_LICENSES.txt](installer/THIRD_PARTY_LICENSES.txt)
