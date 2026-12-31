# Demo in English

This demo teaches a short lesson on RAG and agents while using Inkboard's features one by one. [한국어](기능-데모.md)

[![A demo that uses Inkboard's features during a lesson on RAG and agents](demo/inkboard-demo-en.gif)](demo/inkboard-demo-en.gif)

Inkboard is a free, open-source app for Windows and macOS that lets you write over anything on your screen. Download it from the [latest release](https://github.com/BAEM1N/inkboard/releases/latest).

**The app's menus are in Korean only.** Each step below gives the Korean label next to its English meaning. The rest of this manual is also in Korean.

The scenes come from version 1.4.0 on Windows. The magnifier, the screen zoom, the attendee's view and the mouse pointer were composited to match the app.

- [Start on a whiteboard](#start-on-a-whiteboard)
- [Replay and save](#replay-and-save)
- [PDF page 1: RAG](#pdf-page-1-rag)
- [PDF page 2: Agents](#pdf-page-2-agents)
- [Presenting and taking a break](#presenting-and-taking-a-break)
- [Screen sharing](#screen-sharing)
- [Settings and wrapping up](#settings-and-wrapping-up)

## Start on a whiteboard

### 1. Turn on the whiteboard

Hover over the board button on the toolbar and pick the middle icon, the whiteboard. The left icon is the transparent board for writing over your screen, and the right one is the dark board.

<img src="demo/en/01-board.png" width="720" alt="The board menu with transparent, white and dark boards">

### 2. Turn on GIF recording and shape correction

Press **⋯** to open settings. Turn on **GIF 함께 저장** (save a GIF too) and **도형 자동 보정** (shape correction). A recording badge appears at the top left.

<img src="demo/en/02-settings.png" width="720" alt="The settings panel with both options turned on">

### 3. Pick a font

Go to **⋯ → 글꼴** (font). **모든 글꼴** (all fonts) lists every font installed on your PC.

<img src="demo/en/03-font.png" width="720" alt="The font list with one font selected">

### 4. Type text

Pick the text tool from the pen menu and click where you want to type. Start a line with `#` to make a heading. Press Esc or click elsewhere to finish.

<img src="demo/en/04-text.png" width="720" alt="Typing a Markdown heading in a text box">

### 5. Clean up rough shapes

With shape correction on, a rectangle, ellipse or arrow drawn with the pen snaps into shape when you lift the pen.

| While drawing | After lifting the pen |
|:---:|:---:|
| <img src="demo/en/05-shape-a.png" alt="A rectangle with shaky lines"> | <img src="demo/en/05-shape-b.png" alt="The same rectangle with straight lines"> |

### 6. Add arrows and notes

Connect the shapes with the arrow from the line menu. Start a line with `-` to make a list. The size button changes both line width and text size.

<img src="demo/en/06-arrow.png" width="720" alt="A whiteboard with arrows from LLM to RAG and Agent, with notes">

## Replay and save

### 7. Replay your notes

**⋯ → 최근 판서 재생** (replay recent notes) draws everything again in the order you wrote it.

<img src="demo/en/07-replay.png" width="720" alt="The notes being drawn again from the start">

### 8. Capture the screen

Press the camera. The screen is saved as a PNG and copied to the clipboard. Because GIF recording is on, a GIF of the writing is saved as well. Click the thumbnail at the bottom right to open the image.

<img src="demo/en/08-capture.png" width="720" alt="A capture thumbnail at the bottom right">

### 9. Capture only what you need

Hover over the camera, pick the crop icon and drag over an area. Press Esc to cancel.

<img src="demo/en/09-area.png" width="720" alt="The selected area is bright and the rest is dimmed">

### 10. Switch to the dark board

Your notes stay when you change the board.

<img src="demo/en/10-dark.png" width="720" alt="The same notes on the dark board">

### 11. Restore notes after a restart

The screen starts empty when you reopen the app. Go to **⋯ → 지난 판서** (previous notes) and press **불러오기** (load) to bring them back. Only the notes from the last session are kept.

| Before loading | After loading |
|:---:|:---:|
| <img src="demo/en/11-previous-a.png" alt="Pointing at the load button in settings"> | <img src="demo/en/11-previous-b.png" alt="The earlier notes are back"> |

## PDF page 1: RAG

### 12. Open a PDF

Clear the board with the trash button, go back to the transparent board, then choose a file from **⋯ → PDF 열기** (open PDF).

| Menu | The opened PDF |
|:---:|:---:|
| <img src="demo/en/12-open-a.png" alt="Pointing at open PDF at the top of settings"> | <img src="demo/en/12-open-b.png" alt="PDF page 1 with a diagram of RAG"> |

### 13. Highlighter

Pick the highlighter from the pen menu and mark the two chunks closest to the question.

<img src="demo/en/13-highlighter.png" width="720" alt="Two table rows highlighted in yellow">

### 14. Pen

Switch to the pen and write `k = 2`, meaning only the top two chunks are used.

<img src="demo/en/14-pen.png" width="720" alt="k = 2 handwritten in red next to the table">

### 15. Line

Use the straight line from the line menu to cross out the chunk that is dropped. Hold Shift to snap to horizontal, vertical or 45°.

<img src="demo/en/15-line.png" width="720" alt="The third row crossed out">

### 16. Ellipse

Pick the ellipse from the shape menu and drag. Here it is drawn in the wrong place on purpose.

<img src="demo/en/16-ellipse.png" width="720" alt="A red ellipse drawn below the table">

### 17. Move and resize

Press the select tool, grab the ellipse by its line and drag it onto the vector DB. Drag a corner handle to resize it.

<img src="demo/en/17-select.png" width="720" alt="The ellipse being moved onto the vector DB">

### 18. Recolor

While a shape is selected, pressing a color changes only that shape. The custom color panel has suggested colors and a color picker.

<img src="demo/en/18-color.png" width="720" alt="The ellipse recolored green from the custom color panel">

### 19. Math

Wrap LaTeX in `$` inside a text box to draw a formula.

| While typing | When finished |
|:---:|:---:|
| <img src="demo/en/19-math-a.png" alt="Typing LaTeX in a text box"> | <img src="demo/en/19-math-b.png" alt="The cosine similarity formula drawn on the page"> |

### 20. Eraser

The eraser removes the whole of every stroke it touches.

| Before | After |
|:---:|:---:|
| <img src="demo/en/20-erase-a.png" alt="A stray wavy line on the left"> | <img src="demo/en/20-erase-b.png" alt="The wavy line is gone"> |

### 21. Undo and redo

Undo brings the erased stroke back. Redo removes it again.

<img src="demo/en/21-undo.png" width="720" alt="The erased wavy line is back">

### 22. Hide your notes

Press the eye icon at the top to hide your notes and show only the original page. Press it again to bring them back.

<img src="demo/en/22-hide.png" width="720" alt="The PDF page with the notes hidden">

## PDF page 2: Agents

### 23. Turn the page

Press the pointer tool to control the PDF with your mouse and keyboard. Use the arrow keys to go to page 2. The notes on page 1 are saved, and the new page starts clean.

<img src="demo/en/23-cursor.png" width="720" alt="PDF page 2 without notes">

### 24. Number the steps

Number the steps with the pen, then draw the loop from the result back to the plan.

<img src="demo/en/24-agent.png" width="720" alt="Plan, tool call and observe are numbered, with an arrow looping back">

### 25. Rectangle and dashed line

Frame the tool call with the rectangle from the shape menu, then connect a note with the dashed line from the line menu.

<img src="demo/en/25-rectangle.png" width="720" alt="The tool call framed in blue and connected to a note">

### 26. Go back to page 1

Notes are saved separately for each page, so page 1 is just as you left it.

<img src="demo/en/26-page.png" width="720" alt="The notes on page 1 are still there">

## Presenting and taking a break

### 27. Spotlight

Turn on the spotlight from the presenter button. Only the area around the pointer stays bright.

<img src="demo/en/27-spotlight.png" width="720" alt="Only the vector DB is bright">

### 28. Magnifier

Enlarges a circle around the pointer.

<img src="demo/en/28-magnifier.png" width="720" alt="The first table row under the magnifier">

### 29. Screen zoom

Enlarges the whole screen around the pointer, from 1.5× to 5×.

<img src="demo/en/29-zoom.png" width="720" alt="The whole screen at 2x">

### 30. Clock with a message

Press the clock button for a full-screen clock. It always shows Korean time (UTC+9). Click near the top to add a message such as "Break".

<img src="demo/en/30-clock.png" width="720" alt="A full-screen clock with the message Break">

### 31. Timer

Press the clock button again to switch to the timer. It starts at five minutes. Press the play icon or Enter to start it.

<img src="demo/en/31-timer.png" width="720" alt="A full-screen timer counting down from five minutes">

## Screen sharing

### 32. Show your screen in a browser

Go to **⋯ → 화면 공유** (screen sharing) and turn on **브라우저에서 보기** (view in browser). An address and a QR code appear. Anyone on the same network can open the address in a browser and watch. The address and the QR code are blurred here.

| Sharing panel | What attendees see |
|:---:|:---:|
| <img src="demo/en/32-share-a.png" alt="The sharing panel with viewing turned on"> | <img src="demo/en/32-share-b.png" alt="The notes shown in an attendee's browser"> |

Turn on **암호 묻기** (ask for a code) to require a six-digit code. The QR code already includes it.

<img src="demo/en/32-share-c.png" width="720" alt="The attendee's browser asking for a six-digit code">

## Settings and wrapping up

### 33. Toolbar size

Choose from 80% to 130% under **⋯ → 툴바 크기** (toolbar size).

<img src="demo/en/33-size.png" width="720" alt="The toolbar enlarged to 130%">

### 34. Shortcuts

Open **⋯ → 단축키** (shortcuts), click a feature and press the new key combination.

<img src="demo/en/34-shortcuts.png" width="720" alt="The shortcut window listing a key combination for each feature">

### 35. Save a PDF with your notes

**⋯ → 판서 담아 PDF로 저장** (save as PDF with notes) creates a new PDF in the capture folder with the notes from every page. The original file is not changed.

| Menu | The saved PDF |
|:---:|:---:|
| <img src="demo/en/35-save-a.png" alt="Pointing at save as PDF with notes"> | <img src="demo/en/35-save-b.png" alt="Both pages of the saved PDF with notes"> |

### 36. Clear every page

To start fresh for the next class, press **⋯ → 모든 쪽 판서 지우기** (clear notes on every page). This cannot be undone, so the app asks first. **취소** means cancel and **모두 지우기** means clear all.

<img src="demo/en/36-clear.png" width="720" alt="The app asking whether to clear the notes on every page">
