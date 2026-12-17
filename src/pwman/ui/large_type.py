"""Large-type view: shows a password in big, numbered, colour-coded characters.

Useful when you have to read a password and type it on another device (TV, phone, game
console) where you can't paste.
"""

from __future__ import annotations

import math

from PySide6.QtCore import QRectF, QSize, Qt
from PySide6.QtGui import QColor, QFont, QFontMetricsF, QGuiApplication, QPainter
from PySide6.QtWidgets import QHBoxLayout, QSizePolicy, QVBoxLayout, QWidget

from . import theme
from .widgets import Dialog, button, label

# Characters that are easy to confuse get a small caption under them.
AMBIGUOUS = {
    "l": "lower L", "I": "upper i", "1": "one", "|": "bar", "!": "exclam.",
    "0": "zero", "O": "upper o", "o": "lower o",
    "'": "quote", '"': "dbl quote", "`": "backtick", ",": "comma", ".": "period",
    ";": "semicolon", ":": "colon", "-": "dash", "_": "underscore", "~": "tilde",
}
SYMBOL_COLOR = "#e8590c"
MAX_PER_ROW = 12


def char_kind(ch: str) -> str:
    if ch == " ":
        return "space"
    if ch.isdigit():
        return "digit"
    if ch.isalpha():
        return "upper" if ch.isupper() else "lower"
    return "symbol"


def layout_rows(n: int, max_per_row: int = MAX_PER_ROW) -> int:
    """Cells per row, balanced so the last row isn't nearly empty (20 -> 10 + 10)."""
    if n <= 0:
        return 1
    rows = math.ceil(n / max_per_row)
    return math.ceil(n / rows)


class LargeTypeView(QWidget):
    """Paints one cell per character: the character, its position, and a caption if ambiguous."""

    def __init__(self, text: str, max_width: int, parent=None):
        super().__init__(parent)
        self.text = text
        self.per_row = layout_rows(len(text))
        self.rows = math.ceil(len(text) / self.per_row) if text else 1
        self.char_font = theme.monospace_font()
        self.small_font = QFont(self.font())
        # Pick the biggest font (64pt down to 18pt) whose row fits in max_width.
        for size in range(64, 17, -2):
            self.char_font.setPointSize(size)
            if self.per_row * self._cell_size().width() <= max_width:
                break
        self.small_font.setPointSizeF(max(8.0, self.char_font.pointSize() / 5))
        self.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        self.setFixedSize(self.sizeHint())

    def _cell_size(self) -> QSize:
        fm = QFontMetricsF(self.char_font)
        w = max(fm.horizontalAdvance("W"), fm.horizontalAdvance("@")) * 1.35 + 8
        h = fm.height() * 1.15 + 2 * QFontMetricsF(self.small_font).height() + 14
        return QSize(math.ceil(w), math.ceil(h))

    def sizeHint(self):  # noqa: N802
        cell = self._cell_size()
        return QSize(cell.width() * self.per_row, cell.height() * self.rows)

    def paintEvent(self, _):  # noqa: N802
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        c = theme.colors()
        cell = self._cell_size()
        fm = QFontMetricsF(self.char_font)
        small_h = QFontMetricsF(self.small_font).height()
        colors = {"digit": c["accent"], "symbol": SYMBOL_COLOR, "upper": c["text"],
                  "lower": c["text"], "space": c["muted"]}
        for i, ch in enumerate(self.text):
            row, col = divmod(i, self.per_row)
            r = QRectF(col * cell.width(), row * cell.height(), cell.width(), cell.height())
            box = r.adjusted(3, 3, -3, -3)
            p.setPen(Qt.NoPen)
            p.setBrush(QColor(c["surface"] if i % 2 == 0 else c["surface_alt"]))
            p.drawRoundedRect(box, 8, 8)
            kind = char_kind(ch)
            p.setFont(self.char_font)
            p.setPen(QColor(colors[kind]))
            glyph = "␣" if kind == "space" else ch
            p.drawText(QRectF(box.left(), box.top() + 4, box.width(), fm.height() * 1.15),
                       Qt.AlignCenter, glyph)
            p.setFont(self.small_font)
            p.setPen(QColor(c["muted"]))
            caption = "space" if kind == "space" else AMBIGUOUS.get(ch, "")
            y = box.bottom() - 2 * small_h - 4
            if caption:
                p.drawText(QRectF(box.left(), y, box.width(), small_h), Qt.AlignCenter, caption)
            p.drawText(QRectF(box.left(), y + small_h, box.width(), small_h), Qt.AlignCenter,
                       str(i + 1))
        p.end()


class LargeTypeDialog(Dialog):
    def __init__(self, text: str, title: str, parent=None):
        super().__init__(parent)
        self.setWindowTitle(f"{title} - large type")
        screen = (parent.screen() if parent is not None else None) or QGuiApplication.primaryScreen()
        avail = screen.availableGeometry()
        lay = QVBoxLayout(self)
        lay.setContentsMargins(28, 20, 28, 18)
        lay.setSpacing(14)
        lay.addWidget(label(title, heading=True), alignment=Qt.AlignCenter)
        self.view = LargeTypeView(text, int(avail.width() * 0.9) - 56)
        lay.addWidget(self.view, alignment=Qt.AlignCenter)

        c = theme.colors()
        legend = label(
            f'{len(text)} characters  ·  <span style="color:{c["text"]}">ABC abc</span> letters  ·  '
            f'<span style="color:{c["accent"]}">123</span> numbers  ·  '
            f'<span style="color:{SYMBOL_COLOR}">#$%</span> symbols', muted=True)
        legend.setTextFormat(Qt.RichText)
        row = QHBoxLayout()
        row.addWidget(legend)
        row.addStretch(1)
        close = button("Close", primary=True)
        close.setDefault(True)
        close.clicked.connect(self.accept)
        row.addWidget(close)
        lay.addLayout(row)
