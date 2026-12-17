"""The unlocked vault: sidebar filters, entry list and entry details."""

from __future__ import annotations

from PySide6.QtCore import (
    QAbstractListModel, QMimeData, QModelIndex, QPoint, QRectF, QSize, Qt, QTimer, Signal,
)
from PySide6.QtGui import QColor, QFont, QFontMetrics, QKeySequence, QPainter, QShortcut
from PySide6.QtWidgets import (
    QAbstractItemView, QApplication, QFrame, QHBoxLayout, QLineEdit, QListView, QMenu, QPushButton,
    QScrollArea, QSplitter, QStackedWidget, QStyle, QStyledItemDelegate, QTreeWidget,
    QTreeWidgetItem, QVBoxLayout, QWidget,
)

from ..core import analysis, totp
from ..core.csv_io import _title_from_url
from ..core.models import FOLDER_SEP, Entry, age_in_days, folder_ancestors, in_folder
from ..core.strength import StrengthReport
from . import icons, theme
from .dialogs import fmt_date
from .widgets import (
    Avatar, Card, ScoreBreakdown, StrengthMeter, TotpRing, button, colorize_password, divider,
    label, paint_avatar, tool_button,
)

ENTRY_ROLE = Qt.UserRole
REPORT_ROLE = Qt.UserRole + 1
KEY_ROLE = Qt.UserRole + 2  # sidebar: (kind, value), e.g. ("filter", "all"), ("folder", "Work")
ENTRY_MIME = "application/x-pwman-entry-ids"  # drag & drop carries entry ids only, never secrets

FILTERS = [
    ("all", "All items", "list"),
    ("favorites", "Favorites", "star"),
    ("totp", "With 2FA", "shield"),
]
HEALTH_FILTERS = [
    ("weak", "Weak", "alert"),
    ("reused", "Reused", "repeat"),
    ("old", "Old", "clock"),
]
ALL_ITEMS = ("filter", "all")
NEW_FOLDER = ("action", "new-folder")


def item_key(item: QTreeWidgetItem | None) -> tuple | None:
    """The sidebar key of an item (Qt hands tuples back as lists, so convert)."""
    key = item.data(0, KEY_ROLE) if item is not None else None
    return tuple(key) if key else None


# --------------------------------------------------------------------------- list model / delegate


class EntryListModel(QAbstractListModel):
    def __init__(self, parent=None):
        super().__init__(parent)
        self.items: list[Entry] = []
        self.reports: dict[str, StrengthReport] = {}

    def set_items(self, items: list[Entry], reports: dict[str, StrengthReport]) -> None:
        self.beginResetModel()
        self.items = items
        self.reports = reports
        self.endResetModel()

    def rowCount(self, parent=QModelIndex()):  # noqa: N802
        return 0 if parent.isValid() else len(self.items)

    def data(self, index, role=Qt.DisplayRole):
        if not index.isValid() or index.row() >= len(self.items):
            return None
        entry = self.items[index.row()]
        if role == Qt.DisplayRole:
            return entry.title
        if role == ENTRY_ROLE:
            return entry
        if role == REPORT_ROLE:
            return self.reports.get(entry.id)
        return None

    def row_of(self, entry_id: str) -> int:
        return next((i for i, e in enumerate(self.items) if e.id == entry_id), -1)

    # drag an entry onto a folder in the sidebar
    def flags(self, index):
        base = super().flags(index)
        return base | Qt.ItemIsDragEnabled if index.isValid() else base

    def mimeTypes(self):  # noqa: N802
        return [ENTRY_MIME]

    def mimeData(self, indexes):  # noqa: N802
        ids = [self.items[i.row()].id for i in indexes if i.isValid() and i.row() < len(self.items)]
        data = QMimeData()
        data.setData(ENTRY_MIME, "\n".join(ids).encode())
        return data

    def supportedDragActions(self):  # noqa: N802
        return Qt.CopyAction


class EntryDelegate(QStyledItemDelegate):
    def sizeHint(self, option, index):  # noqa: N802
        return QSize(200, 58)

    def paint(self, p: QPainter, option, index):
        entry: Entry = index.data(ENTRY_ROLE)
        report: StrengthReport | None = index.data(REPORT_ROLE)
        if entry is None:
            return
        c = theme.colors()
        p.save()
        p.setRenderHint(QPainter.Antialiasing)
        r = QRectF(option.rect).adjusted(4, 2, -4, -2)
        if option.state & QStyle.State_Selected:
            p.setPen(Qt.NoPen)
            p.setBrush(QColor(c["selection"]))
            p.drawRoundedRect(r, 8, 8)
        elif option.state & QStyle.State_MouseOver:
            p.setPen(Qt.NoPen)
            p.setBrush(QColor(c["hover"]))
            p.drawRoundedRect(r, 8, 8)

        av = QRectF(r.left() + 10, r.center().y() - 17, 34, 34)
        paint_avatar(p, av, entry.title)

        badges_w = 64
        text_x = av.right() + 12
        text_w = r.right() - text_x - badges_w
        title_font = QFont(option.font)
        title_font.setWeight(QFont.DemiBold)
        p.setFont(title_font)
        p.setPen(QColor(c["text"]))
        fm = QFontMetrics(title_font)
        p.drawText(QRectF(text_x, r.top() + 9, text_w, fm.height()), Qt.AlignLeft | Qt.AlignVCenter,
                   fm.elidedText(entry.title, Qt.ElideRight, int(text_w)))
        sub_font = QFont(option.font)
        sub_font.setPointSizeF(max(7.5, option.font.pointSizeF() - 1))
        p.setFont(sub_font)
        p.setPen(QColor(c["muted"]))
        fm2 = QFontMetrics(sub_font)
        subtitle = entry.username or _title_from_url(entry.url) or " "
        p.drawText(QRectF(text_x, r.bottom() - 9 - fm2.height(), text_w, fm2.height()),
                   Qt.AlignLeft | Qt.AlignVCenter, fm2.elidedText(subtitle, Qt.ElideRight, int(text_w)))

        # badges, right to left: strength dot, 2FA, favourite star
        x = r.right() - 14
        cy = r.center().y()
        if report is not None:
            p.setPen(Qt.NoPen)
            p.setBrush(QColor(theme.strength_color(report.label)))
            p.drawEllipse(QRectF(x - 8, cy - 4, 8, 8))
        x -= 16
        if entry.totp:
            f = QFont(option.font)
            f.setPointSizeF(7)
            f.setBold(True)
            p.setFont(f)
            pill = QRectF(x - 26, cy - 8, 26, 16)
            p.setPen(Qt.NoPen)
            p.setBrush(QColor(c["surface_alt"]))
            p.drawRoundedRect(pill, 5, 5)
            p.setPen(QColor(c["muted"]))
            p.drawText(pill, Qt.AlignCenter, "2FA")
            x -= 32
        if entry.favorite:
            icons.icon("star-filled", "#f5b400").paint(p, int(x - 14), int(cy - 7), 14, 14)
        p.restore()


# --------------------------------------------------------------------------- sidebar


class Sidebar(QTreeWidget):
    """Filters, password health, folder tree and tags. Entries can be dropped on folders."""

    entries_dropped = Signal(list, str)  # entry ids, folder ("" = no folder)
    action_triggered = Signal(str)

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("Sidebar")
        self.setHeaderHidden(True)
        self.setIndentation(14)
        self.setIconSize(QSize(18, 18))
        self.setAcceptDrops(True)
        self.setDropIndicatorShown(True)
        self.setDragDropMode(QAbstractItemView.DropOnly)
        self.setContextMenuPolicy(Qt.CustomContextMenu)
        self.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.setTextElideMode(Qt.ElideRight)
        self.itemClicked.connect(self._clicked)

    def _clicked(self, item: QTreeWidgetItem, _col: int = 0) -> None:
        key = item_key(item)
        if key and key[0] == "action":
            self.action_triggered.emit(key[1])

    def keyPressEvent(self, event):  # noqa: N802
        if event.key() in (Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space) and self.currentItem():
            self._clicked(self.currentItem())
        super().keyPressEvent(event)

    @staticmethod
    def _drop_folder(item: QTreeWidgetItem | None) -> str | None:
        key = item_key(item)
        if key and key[0] == "folder":
            return key[1]
        if key and key[0] == "nofolder":
            return ""
        return None

    def _accepts(self, event) -> bool:
        return event.mimeData().hasFormat(ENTRY_MIME)

    def dragEnterEvent(self, event):  # noqa: N802
        if self._accepts(event):
            event.setDropAction(Qt.CopyAction)
            event.accept()
        else:
            event.ignore()

    def dragMoveEvent(self, event):  # noqa: N802
        item = self.itemAt(event.position().toPoint())
        if self._accepts(event) and self._drop_folder(item) is not None:
            event.setDropAction(Qt.CopyAction)
            event.accept()
        else:
            event.ignore()

    def dropEvent(self, event):  # noqa: N802
        folder = self._drop_folder(self.itemAt(event.position().toPoint()))
        if not self._accepts(event) or folder is None:
            event.ignore()
            return
        ids = [i for i in bytes(event.mimeData().data(ENTRY_MIME)).decode().split("\n") if i]
        event.setDropAction(Qt.CopyAction)
        event.accept()
        if ids:
            self.entries_dropped.emit(ids, folder)


class Chip(QPushButton):
    """Small clickable label for an entry's folder or tag."""

    def __init__(self, text: str, icon_name: str, parent=None):
        super().__init__(text, parent)
        self.setProperty("chip", True)
        self.setIcon(icons.icon(icon_name))
        self.setIconSize(QSize(13, 13))
        self.setCursor(Qt.PointingHandCursor)


# --------------------------------------------------------------------------- detail pane


class FieldRow(QWidget):
    def __init__(self, title: str, parent=None):
        super().__init__(parent)
        lay = QHBoxLayout(self)
        lay.setContentsMargins(0, 2, 0, 2)
        lay.setSpacing(6)
        col = QVBoxLayout()
        col.setSpacing(1)
        col.addWidget(label(title.upper(), field=True))
        self.value = label("", selectable=True)
        self.value.setTextFormat(Qt.PlainText)
        col.addWidget(self.value)
        lay.addLayout(col, 1)
        self.buttons = QHBoxLayout()
        self.buttons.setSpacing(2)
        lay.addLayout(self.buttons)

    def add_button(self, btn) -> None:
        self.buttons.addWidget(btn)


class EntryDetail(QWidget):
    copy_requested = Signal(str, str)  # value, what
    edit_requested = Signal()
    delete_requested = Signal()
    favorite_toggled = Signal(bool)
    open_url_requested = Signal(str)
    history_requested = Signal()
    large_type_requested = Signal(str, str)  # value, title
    folder_clicked = Signal(str)
    tag_clicked = Signal(str)

    def __init__(self, parent=None):
        super().__init__(parent)
        self.entry: Entry | None = None
        self._revealed = False
        self._revealed_fields: set[int] = set()
        self._field_rows: list[QWidget] = []
        root = QVBoxLayout(self)
        root.setContentsMargins(20, 16, 20, 16)
        root.setSpacing(12)

        # header
        head = QHBoxLayout()
        self.avatar = Avatar(48)
        head.addWidget(self.avatar)
        title_box = QVBoxLayout()
        title_box.setSpacing(0)
        self.title = label("", heading=True, selectable=True)
        self.title.setTextFormat(Qt.PlainText)
        self.subtitle = label("", muted=True)
        title_box.addWidget(self.title)
        title_box.addWidget(self.subtitle)
        head.addLayout(title_box, 1)
        self.fav_btn = tool_button("star", "Favorite", checkable=True)
        self.fav_btn.toggled.connect(self._fav_toggled)
        edit = button("Edit", icon_name="edit")
        delete = tool_button("trash", "Delete entry")
        edit.clicked.connect(self.edit_requested.emit)
        delete.clicked.connect(self.delete_requested.emit)
        head.addWidget(self.fav_btn)
        head.addWidget(edit)
        head.addWidget(delete)
        root.addLayout(head)

        # folder + tag chips
        self.chips_box = QWidget()
        self.chips = QHBoxLayout(self.chips_box)
        self.chips.setContentsMargins(0, 0, 0, 0)
        self.chips.setSpacing(6)
        root.addWidget(self.chips_box)

        # credentials card
        card = Card(spacing=6)
        self.username_row = FieldRow("Username")
        self.username_row.add_button(self._copy_btn(lambda: (self.entry.username, "Username")))
        self.password_row = FieldRow("Password")
        self.password_row.value.setFont(theme.monospace_font(11))
        self.password_row.value.setTextFormat(Qt.RichText)
        self.reveal_btn = tool_button("eye", "Show password")
        self.reveal_btn.clicked.connect(self._toggle_reveal)
        self.password_row.add_button(self.reveal_btn)
        big = tool_button("type", "Show in large type (Ctrl+Shift+P)")
        big.clicked.connect(lambda: self.entry and self.large_type_requested.emit(
            self.entry.password, f"{self.entry.title} - password"))
        self.password_row.add_button(big)
        self.password_row.add_button(self._copy_btn(lambda: (self.entry.password, "Password")))
        self.totp_row = FieldRow("2FA code")
        self.totp_row.value.setFont(theme.monospace_font(16))
        self.totp_ring = TotpRing()
        self.totp_row.add_button(self.totp_ring)
        self.totp_row.add_button(self._copy_btn(lambda: (totp.generate(self.entry.totp), "2FA code")))
        self.url_row = FieldRow("Website")
        open_btn = tool_button("external", "Open in browser")
        open_btn.clicked.connect(lambda: self.open_url_requested.emit(self.entry.url))
        self.url_row.add_button(open_btn)
        self.url_row.add_button(self._copy_btn(lambda: (self.entry.url, "Website address"), secret=False))
        self._rows = [self.username_row, self.password_row, self.totp_row, self.url_row]
        self.card = card
        root.addWidget(card)

        # health card
        self.health = Card(spacing=8)
        h_head = QHBoxLayout()
        h_head.addWidget(label("Password health", subheading=True))
        h_head.addStretch(1)
        self.history_btn = button("History", link=True)
        self.history_btn.clicked.connect(self.history_requested.emit)
        h_head.addWidget(self.history_btn)
        self.health.body.addLayout(h_head)
        self.meter = StrengthMeter()
        self.health.body.addWidget(self.meter)
        self.breakdown = ScoreBreakdown()
        self.health.body.addWidget(self.breakdown)
        self.crack = label("", muted=True, wrap=True)
        self.health.body.addWidget(self.crack)
        self.feedback = label("", wrap=True)
        self.health.body.addWidget(self.feedback)
        root.addWidget(self.health)

        # notes
        self.notes_card = Card(spacing=4)
        self.notes_card.body.addWidget(label("NOTES", field=True))
        self.notes = label("", wrap=True, selectable=True)
        self.notes.setTextFormat(Qt.PlainText)
        self.notes_card.body.addWidget(self.notes)
        root.addWidget(self.notes_card)

        self.dates = label("", muted=True, wrap=True)
        root.addWidget(self.dates)
        root.addStretch(1)

        self._timer = QTimer(self)
        self._timer.setInterval(250)
        self._timer.timeout.connect(self._tick)

    def _copy_btn(self, getter, secret=True):
        btn = tool_button("copy", "Copy")
        btn.clicked.connect(lambda: self.copy_requested.emit(*getter()) if self.entry else None)
        btn.setProperty("secret", secret)
        return btn

    def _fav_toggled(self, on: bool) -> None:
        self.fav_btn.setIcon(icons.icon("star-filled", "#f5b400") if on else icons.icon("star"))
        if self.entry is not None and on != self.entry.favorite:
            self.favorite_toggled.emit(on)

    def _toggle_reveal(self) -> None:
        self._revealed = not self._revealed
        self._show_password()

    def _show_password(self) -> None:
        pw = self.entry.password if self.entry else ""
        if self._revealed:
            self.password_row.value.setText(colorize_password(pw))
        else:
            self.password_row.value.setText("•" * min(16, max(8, len(pw))))
        self.reveal_btn.setIcon(icons.icon("eye-off" if self._revealed else "eye"))
        self.reveal_btn.setToolTip("Hide password" if self._revealed else "Show password")

    def set_entry(self, entry: Entry, report: StrengthReport | None) -> None:
        same = self.entry is not None and self.entry.id == entry.id
        self.entry = entry
        if not same:
            self._revealed = False
        self.avatar.set_text(entry.title)
        self.title.setText(entry.title)
        self.subtitle.setText(_title_from_url(entry.url))
        self.subtitle.setVisible(bool(entry.url))
        self.fav_btn.blockSignals(True)
        self.fav_btn.setChecked(entry.favorite)
        self.fav_btn.blockSignals(False)
        self.fav_btn.setIcon(icons.icon("star-filled", "#f5b400") if entry.favorite else icons.icon("star"))

        self.username_row.value.setText(entry.username)
        self.username_row.setVisible(bool(entry.username))
        self.password_row.setVisible(bool(entry.password))
        self._show_password()
        self.totp_row.setVisible(entry.totp is not None)
        self.url_row.value.setText(entry.url)
        self.url_row.setVisible(bool(entry.url))
        if not same:
            self._revealed_fields.clear()
        self._build_fields(entry)
        self._build_chips(entry)

        if entry.totp:
            self._tick()
            self._timer.start()
        else:
            self._timer.stop()

        self.health.setVisible(bool(entry.password) and report is not None)
        if entry.password and report is not None:
            self.meter.set_report(report)
            self.breakdown.set_report(report, entry.password)
            self.crack.setText(f"Estimated time to crack offline: {report.crack_time}."
                               if report.crack_time else "")
            self.feedback.setText("\n".join(f"• {f}" for f in report.feedback)
                                  if report.feedback else "✔ No problems found.")
        n = len(entry.password_history)
        self.history_btn.setText(f"History ({n})")
        self.history_btn.setVisible(n > 0)

        self.notes.setText(entry.notes)
        self.notes_card.setVisible(bool(entry.notes.strip()))
        changed = age_in_days(entry.password_changed_at)
        changed_txt = ("today" if changed == 0 else f"{changed} days ago") if changed is not None else "-"
        self.dates.setText(f"Created {fmt_date(entry.created_at)}  ·  Modified "
                           f"{fmt_date(entry.updated_at)}  ·  Password changed {changed_txt}")

    def _build_fields(self, entry: Entry) -> None:
        """(Re)create the custom field rows and the dividers between all visible rows."""
        body = self.card.body
        while body.count():
            body.takeAt(0)
        for w in self._field_rows:
            w.setParent(None)
            w.deleteLater()
        self._field_rows = []
        for i, cf in enumerate(entry.fields):
            row = FieldRow(cf.name or "Field")
            if cf.hidden:
                shown = i in self._revealed_fields
                row.value.setFont(theme.monospace_font(11))
                row.value.setText(cf.value if shown else "•" * min(16, max(6, len(cf.value))))
                eye = tool_button("eye-off" if shown else "eye", "Hide" if shown else "Show")
                eye.clicked.connect(lambda _=False, i=i: self._toggle_field(i))
                row.add_button(eye)
                big = tool_button("type", "Show in large type")
                big.clicked.connect(lambda _=False, cf=cf: self.large_type_requested.emit(
                    cf.value, f"{self.entry.title} - {cf.name}"))
                row.add_button(big)
            else:
                row.value.setText(cf.value)
            row.add_button(self._copy_btn(lambda cf=cf: (cf.value, cf.name or "Field")))
            self._field_rows.append(row)
        visible = [r for r in self._rows if not r.isHidden()] + self._field_rows
        for i, row in enumerate(visible):
            if i:
                d = divider()
                self._field_rows.append(d)  # deleted on the next rebuild
                body.addWidget(d)
            body.addWidget(row)
        self.card.setVisible(bool(visible))

    def _toggle_field(self, index: int) -> None:
        self._revealed_fields ^= {index}
        if self.entry:
            self._build_fields(self.entry)

    def _build_chips(self, entry: Entry) -> None:
        while self.chips.count():
            w = self.chips.takeAt(0).widget()
            if w is not None:
                w.setParent(None)
                w.deleteLater()
        if entry.folder:
            chip = Chip(entry.folder.replace(FOLDER_SEP, " › "), "folder")
            chip.setToolTip("Show this folder")
            chip.clicked.connect(lambda: self.folder_clicked.emit(entry.folder))
            self.chips.addWidget(chip)
        for tag in entry.tags:
            chip = Chip(tag, "tag")
            chip.setToolTip("Show entries with this tag")
            chip.clicked.connect(lambda _=False, t=tag: self.tag_clicked.emit(t))
            self.chips.addWidget(chip)
        self.chips.addStretch(1)
        self.chips_box.setVisible(bool(entry.folder or entry.tags))

    def clear(self) -> None:
        self._timer.stop()
        self.entry = None
        self._revealed = False
        self._revealed_fields.clear()
        for row in self._rows:
            row.value.clear()
        for w in self._field_rows:
            w.setParent(None)
            w.deleteLater()
        self._field_rows = []
        self.notes.clear()

    def _tick(self) -> None:
        if not self.entry or not self.entry.totp:
            self._timer.stop()
            return
        cfg = self.entry.totp
        try:
            self.totp_row.value.setText(totp.format_code(totp.generate(cfg)))
        except ValueError:
            self.totp_row.value.setText("invalid secret")
        self.totp_ring.set_time(totp.seconds_remaining(cfg), cfg.period)


# --------------------------------------------------------------------------- the page


class VaultView(QWidget):
    new_requested = Signal()
    edit_requested = Signal(str)
    delete_requested = Signal(str)
    copy_requested = Signal(str, str)
    open_url_requested = Signal(str)
    favorite_changed = Signal(str, bool)
    history_requested = Signal(str)
    import_requested = Signal()
    generator_requested = Signal()
    security_requested = Signal()
    settings_requested = Signal()
    lock_requested = Signal()
    large_type_requested = Signal(str, str)  # value, title
    move_requested = Signal(list, str)  # entry ids, folder ("" = no folder)
    new_folder_requested = Signal(str, list)  # parent folder, entry ids to move into it
    rename_folder_requested = Signal(str)
    delete_folder_requested = Signal(str)
    rename_tag_requested = Signal(str)
    delete_tag_requested = Signal(str)

    def __init__(self, parent=None):
        super().__init__(parent)
        self.entries: list[Entry] = []
        self.folders: list[str] = []
        self.reports: dict[str, StrengthReport] = {}
        self.report: analysis.SecurityReport | None = None
        self.max_age_days = 365
        self._collapsed: set[str] = set()  # folders the user collapsed in the sidebar
        self._active_key: tuple = ALL_ITEMS  # sidebar filter in effect

        root = QVBoxLayout(self)
        root.setContentsMargins(14, 12, 14, 8)
        root.setSpacing(10)

        # top bar
        bar = QHBoxLayout()
        bar.setSpacing(8)
        self.search = QLineEdit()
        self.search.setPlaceholderText("Search names, usernames, websites, notes, folders, tags   "
                                       "(Ctrl+F)")
        self.search.addAction(icons.icon("search"), QLineEdit.LeadingPosition)
        self.search.setClearButtonEnabled(True)
        self.search.setMinimumHeight(34)
        self.search.textChanged.connect(lambda _: self.refresh())
        bar.addWidget(self.search, 1)
        new_btn = button("New entry", primary=True, icon_name="plus")
        new_btn.setMinimumHeight(34)
        new_btn.clicked.connect(self.new_requested.emit)
        bar.addWidget(new_btn)
        for name, tip, sig in (("dice", "Password generator (Ctrl+G)", self.generator_requested),
                               ("shield", "Security report", self.security_requested),
                               ("settings", "Settings", self.settings_requested),
                               ("lock", "Lock vault (Ctrl+L)", self.lock_requested)):
            b = tool_button(name, tip)
            b.setIconSize(QSize(20, 20))
            b.setMinimumSize(34, 34)
            b.clicked.connect(sig.emit)
            bar.addWidget(b)
        root.addLayout(bar)

        splitter = QSplitter(Qt.Horizontal)
        splitter.setChildrenCollapsible(False)

        # sidebar
        self.sidebar = Sidebar()
        self.sidebar.setMinimumWidth(180)
        self.sidebar.setMaximumWidth(280)
        self._sidebar_items: dict[tuple, QTreeWidgetItem] = {}
        self._rebuild_sidebar()
        self.sidebar.currentItemChanged.connect(self._sidebar_changed)
        self.sidebar.itemExpanded.connect(lambda it: self._collapsed.discard(self._folder_of(it)))
        self.sidebar.itemCollapsed.connect(lambda it: self._collapsed.add(self._folder_of(it)))
        self.sidebar.entries_dropped.connect(self.move_requested.emit)
        self.sidebar.action_triggered.connect(
            lambda a: a == "new-folder" and self.new_folder_requested.emit("", []))
        self.sidebar.customContextMenuRequested.connect(self._sidebar_menu)
        splitter.addWidget(self.sidebar)

        # entry list
        list_box = QWidget()
        lb = QVBoxLayout(list_box)
        lb.setContentsMargins(0, 0, 0, 0)
        self.model = EntryListModel(self)
        self.list = QListView()
        self.list.setModel(self.model)
        self.list.setItemDelegate(EntryDelegate(self.list))
        self.list.setMouseTracking(True)
        self.list.setUniformItemSizes(True)
        self.list.setMinimumWidth(260)
        self.list.setDragEnabled(True)
        self.list.setDragDropMode(QAbstractItemView.DragOnly)
        self.list.setContextMenuPolicy(Qt.CustomContextMenu)
        self.list.customContextMenuRequested.connect(self._entry_menu)
        self.list.selectionModel().currentChanged.connect(lambda *_: self._show_current())
        self.list.doubleClicked.connect(lambda _: self._emit_current(self.edit_requested))
        lb.addWidget(self.list)
        splitter.addWidget(list_box)

        # detail / empty states
        self.right = QStackedWidget()
        self.detail = EntryDetail()
        scroll = QScrollArea()
        scroll.setObjectName("DetailScroll")
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        self.detail.setObjectName("DetailContent")
        scroll.setWidget(self.detail)
        self.placeholder = self._make_placeholder()
        self.empty_vault = self._make_empty_vault()
        self.right.addWidget(self.placeholder)
        self.right.addWidget(scroll)
        self.right.addWidget(self.empty_vault)
        self._detail_scroll = scroll
        splitter.addWidget(self.right)
        splitter.setStretchFactor(0, 0)
        splitter.setStretchFactor(1, 1)
        splitter.setStretchFactor(2, 2)
        splitter.setSizes([190, 330, 520])
        root.addWidget(splitter, 1)

        self.detail.copy_requested.connect(self.copy_requested.emit)
        self.detail.edit_requested.connect(lambda: self._emit_current(self.edit_requested))
        self.detail.delete_requested.connect(lambda: self._emit_current(self.delete_requested))
        self.detail.open_url_requested.connect(self.open_url_requested.emit)
        self.detail.history_requested.connect(lambda: self._emit_current(self.history_requested))
        self.detail.favorite_toggled.connect(
            lambda on: self.detail.entry and self.favorite_changed.emit(self.detail.entry.id, on))
        self.detail.large_type_requested.connect(self.large_type_requested.emit)
        self.detail.folder_clicked.connect(lambda f: self.select_key(("folder", f)))
        self.detail.tag_clicked.connect(lambda t: self.select_key(("tag", t.casefold())))

        copy_pw = QShortcut(QKeySequence.Copy, self.list)
        copy_pw.setContext(Qt.WidgetShortcut)
        copy_pw.activated.connect(self.copy_password)
        enter = QShortcut(QKeySequence(Qt.Key_Return), self.list)
        enter.setContext(Qt.WidgetShortcut)
        enter.activated.connect(lambda: self._emit_current(self.edit_requested))

    def _make_placeholder(self) -> QWidget:
        w = QWidget()
        lay = QVBoxLayout(w)
        lay.addStretch(1)
        self.placeholder_text = label("Select an entry to see its details", muted=True)
        lay.addWidget(self.placeholder_text, alignment=Qt.AlignCenter)
        lay.addStretch(2)
        return w

    def _make_empty_vault(self) -> QWidget:
        w = QWidget()
        lay = QVBoxLayout(w)
        lay.addStretch(1)
        box = QVBoxLayout()
        box.setSpacing(10)
        box.addWidget(label("Your vault is empty", heading=True), alignment=Qt.AlignCenter)
        box.addWidget(label("Add your first password, or import the passwords saved in your browser\n"
                            "(Chrome, Edge, Firefox) or another password manager.", muted=True),
                      alignment=Qt.AlignCenter)
        row = QHBoxLayout()
        row.addStretch(1)
        add = button("Add a password", primary=True, icon_name="plus")
        imp = button("Import from CSV...", icon_name="import")
        add.clicked.connect(self.new_requested.emit)
        imp.clicked.connect(self.import_requested.emit)
        row.addWidget(add)
        row.addWidget(imp)
        row.addStretch(1)
        box.addLayout(row)
        lay.addLayout(box)
        lay.addStretch(2)
        return w

    # ------------------------------------------------------------------ data
    def set_entries(self, entries: list[Entry], max_age_days: int, select: str | None = None,
                    folders: list[str] | None = None) -> None:
        self.entries = entries
        if folders is None:
            folders = sorted({a for e in entries for a in folder_ancestors(e.folder)},
                             key=lambda f: f.casefold().split(FOLDER_SEP))
        self.folders = folders
        self.max_age_days = max_age_days
        self.report = analysis.build_report(entries, max_age_days)
        self.reports = self.report.reports
        self._rebuild_sidebar()
        self.refresh(select)

    # ------------------------------------------------------------------ sidebar
    @staticmethod
    def _folder_of(item: QTreeWidgetItem) -> str:
        key = item_key(item)
        return key[1] if key and key[0] == "folder" else ""

    def _section(self, text: str) -> QTreeWidgetItem:
        item = QTreeWidgetItem([text.upper()])
        item.setFlags(Qt.NoItemFlags)
        f = item.font(0)
        f.setPointSizeF(8)
        f.setBold(True)
        item.setFont(0, f)
        item.setForeground(0, QColor(theme.colors()["muted"]))
        item.setSizeHint(0, QSize(100, 32))
        self.sidebar.addTopLevelItem(item)
        return item

    def _item(self, key: tuple, text: str, icon_name: str, count: int | None = None,
              parent: QTreeWidgetItem | None = None) -> QTreeWidgetItem:
        item = QTreeWidgetItem([f"{text}  ({count})" if count else text])
        item.setIcon(0, icons.icon(icon_name))
        item.setData(0, KEY_ROLE, key)
        item.setToolTip(0, text)
        if parent is None:
            self.sidebar.addTopLevelItem(item)
        else:
            parent.addChild(item)
        self._sidebar_items[key] = item
        return item

    def _rebuild_sidebar(self) -> None:
        """Rebuild filters, folders and tags with their counts, keeping the selection."""
        current = self.current_key()
        sb = self.sidebar
        sb.blockSignals(True)
        sb.clear()
        self._sidebar_items = {}
        entries, r = self.entries, self.report
        counts = {
            "all": len(entries),
            "favorites": sum(e.favorite for e in entries),
            "totp": sum(e.totp is not None for e in entries),
            "weak": len(r.weak) if r else 0,
            "reused": len(r.reused) if r else 0,
            "old": len(r.old) if r else 0,
        }
        for key, text, icon_name in FILTERS:
            self._item(("filter", key), text, icon_name, counts[key])
        self._sidebar_items[ALL_ITEMS].setText(0, f"All items  ({counts['all']})")

        self._section("Password health")
        for key, text, icon_name in HEALTH_FILTERS:
            item = self._item(("filter", key), text, icon_name, counts[key])
            if counts[key]:
                item.setForeground(0, QColor(theme.STRENGTH_COLORS["Very weak"]))

        self._section("Folders")
        folder_counts: dict[str, int] = {}
        for e in entries:
            parts = e.folder.split(FOLDER_SEP) if e.folder else []
            for i in range(len(parts)):
                path = FOLDER_SEP.join(parts[: i + 1])
                folder_counts[path] = folder_counts.get(path, 0) + 1
        for path in self.folders:
            parent_path, _, name = path.rpartition(FOLDER_SEP)
            parent = self._sidebar_items.get(("folder", parent_path)) if parent_path else None
            self._item(("folder", path), name, "folder", folder_counts.get(path, 0), parent)
        if self.folders:
            unfiled = sum(1 for e in entries if not e.folder)
            self._item(("nofolder", ""), "No folder", "inbox", unfiled)
        new = QTreeWidgetItem(["New folder..."])
        new.setIcon(0, icons.icon("folder-plus"))
        new.setData(0, KEY_ROLE, NEW_FOLDER)
        new.setFlags(Qt.ItemIsEnabled)
        new.setForeground(0, QColor(theme.colors()["muted"]))
        sb.addTopLevelItem(new)

        tags: dict[str, tuple[str, int]] = {}
        for e in entries:
            for t in e.tags:
                name, n = tags.get(t.casefold(), (t, 0))
                tags[t.casefold()] = (name, n + 1)
        if tags:
            self._section("Tags")
            for key in sorted(tags):
                name, n = tags[key]
                self._item(("tag", key), name, "tag", n)

        for path in self.folders:
            item = self._sidebar_items.get(("folder", path))
            if item is not None and item.childCount():
                item.setExpanded(path not in self._collapsed)
        target = self._sidebar_items.get(current) or self._sidebar_items[ALL_ITEMS]
        parent = target.parent()
        while parent is not None:  # make sure the selection is visible
            parent.setExpanded(True)
            parent = parent.parent()
        sb.setCurrentItem(target)
        self._active_key = item_key(target)
        sb.blockSignals(False)

    def _sidebar_changed(self, current: QTreeWidgetItem | None, previous: QTreeWidgetItem | None) -> None:
        key = item_key(current)
        if not key:
            return
        if key[0] == "action":
            # "New folder..." is a button, not a filter: keep showing the previous list.
            if QApplication.mouseButtons() != Qt.NoButton and previous is not None:
                self.sidebar.blockSignals(True)
                self.sidebar.setCurrentItem(previous)
                self.sidebar.blockSignals(False)
            return
        self._active_key = key
        self.refresh()

    def current_key(self) -> tuple:
        return self._active_key

    def current_folder(self) -> str:
        """The folder selected in the sidebar ("" if none) - the default for new entries."""
        kind, value = self.current_key()
        return value if kind == "folder" else ""

    def select_key(self, key: tuple) -> None:
        item = self._sidebar_items.get(key)
        if item is not None:
            parent = item.parent()
            while parent is not None:
                parent.setExpanded(True)
                parent = parent.parent()
            self.sidebar.setCurrentItem(item)

    def _visible_entries(self) -> list[Entry]:
        kind, value = self.current_key()
        r = self.report
        if kind == "folder":
            items = [e for e in self.entries if e.folder and in_folder(e.folder, value)]
        elif kind == "nofolder":
            items = [e for e in self.entries if not e.folder]
        elif kind == "tag":
            items = [e for e in self.entries if any(t.casefold() == value for t in e.tags)]
        elif value == "favorites":
            items = [e for e in self.entries if e.favorite]
        elif value == "totp":
            items = [e for e in self.entries if e.totp]
        elif value in ("weak", "reused", "old") and r is not None:
            ids = {e.id for e in getattr(r, value)}
            items = [e for e in self.entries if e.id in ids]
        else:
            items = list(self.entries)
        words = self.search.text().casefold().split()
        if words:
            items = [e for e in items if all(w in e.search_text() for w in words)]
        return sorted(items, key=lambda e: (e.title.casefold(), e.username.casefold()))

    def _sidebar_menu(self, pos: QPoint) -> None:
        item = self.sidebar.itemAt(pos)
        key = item_key(item)
        menu = QMenu(self)
        if key and key[0] == "folder":
            path = key[1]
            menu.addAction(icons.icon("folder-plus"), "New sub-folder...",
                           lambda: self.new_folder_requested.emit(path, []))
            menu.addAction(icons.icon("edit"), "Rename / move folder...",
                           lambda: self.rename_folder_requested.emit(path))
            menu.addAction(icons.icon("trash"), "Delete folder...",
                           lambda: self.delete_folder_requested.emit(path))
        elif key and key[0] == "tag":
            name = item.toolTip(0)
            menu.addAction(icons.icon("edit"), "Rename tag...", lambda: self.rename_tag_requested.emit(name))
            menu.addAction(icons.icon("trash"), "Remove tag from all entries...",
                           lambda: self.delete_tag_requested.emit(name))
        else:
            menu.addAction(icons.icon("folder-plus"), "New folder...",
                           lambda: self.new_folder_requested.emit("", []))
        menu.exec(self.sidebar.viewport().mapToGlobal(pos))

    def _entry_menu(self, pos: QPoint) -> None:
        idx = self.list.indexAt(pos)
        if not idx.isValid():
            return
        self.list.setCurrentIndex(idx)
        e: Entry = idx.data(ENTRY_ROLE)
        menu = QMenu(self)
        if e.username:
            menu.addAction(icons.icon("copy"), "Copy username", self.copy_username)
        if e.password:
            menu.addAction(icons.icon("copy"), "Copy password", self.copy_password)
        if e.totp:
            menu.addAction(icons.icon("copy"), "Copy 2FA code", self.copy_totp)
        if e.password:
            menu.addAction(icons.icon("type"), "Show password in large type", self.show_large_type)
        if e.url:
            menu.addAction(icons.icon("external"), "Open website", self.open_url)
        menu.addSeparator()
        menu.addAction(icons.icon("edit"), "Edit...", lambda: self.edit_requested.emit(e.id))
        menu.addAction(icons.icon("star-filled" if e.favorite else "star", "#f5b400"),
                       "Remove from favorites" if e.favorite else "Add to favorites",
                       lambda: self.favorite_changed.emit(e.id, not e.favorite))
        move = menu.addMenu(icons.icon("move"), "Move to folder")
        no_folder = move.addAction(icons.icon("inbox"), "No folder", lambda: self.move_requested.emit([e.id], ""))
        no_folder.setEnabled(bool(e.folder))
        if self.folders:
            move.addSeparator()
        for path in self.folders:
            act = move.addAction(icons.icon("folder"), path.replace(FOLDER_SEP, " › "),
                                 lambda p=path: self.move_requested.emit([e.id], p))
            act.setEnabled(path != e.folder)
        move.addSeparator()
        move.addAction(icons.icon("folder-plus"), "New folder...",
                       lambda: self.new_folder_requested.emit("", [e.id]))
        menu.addSeparator()
        menu.addAction(icons.icon("trash"), "Delete...", lambda: self.delete_requested.emit(e.id))
        menu.exec(self.list.viewport().mapToGlobal(pos))

    def refresh(self, select: str | None = None) -> None:
        current = select or (self.detail.entry.id if self.detail.entry else None)
        items = self._visible_entries()
        self.model.set_items(items, self.reports)
        row = self.model.row_of(current) if current else -1
        if row < 0 and items:
            row = 0
        if row >= 0:
            self.list.setCurrentIndex(self.model.index(row))
            self.list.scrollTo(self.model.index(row))
        self._show_current()

    def _show_current(self) -> None:
        idx = self.list.currentIndex()
        entry = idx.data(ENTRY_ROLE) if idx.isValid() else None
        if not self.entries:
            self.detail.clear()
            self.right.setCurrentWidget(self.empty_vault)
        elif entry is None:
            self.detail.clear()
            self.placeholder_text.setText("No matching entries" if not self.model.items
                                          else "Select an entry to see its details")
            self.right.setCurrentWidget(self.placeholder)
        else:
            self.detail.set_entry(entry, self.reports.get(entry.id))
            self.right.setCurrentWidget(self._detail_scroll)

    def selected_entry(self) -> Entry | None:
        idx = self.list.currentIndex()
        return idx.data(ENTRY_ROLE) if idx.isValid() else None

    def _emit_current(self, signal) -> None:
        entry = self.selected_entry()
        if entry:
            signal.emit(entry.id)

    def select_entry(self, entry_id: str) -> None:
        self.search.clear()
        self.select_key(ALL_ITEMS)
        self.refresh(entry_id)

    def focus_search(self) -> None:
        self.search.setFocus()
        self.search.selectAll()

    def copy_password(self) -> None:
        e = self.selected_entry()
        if e and e.password:
            self.copy_requested.emit(e.password, "Password")

    def copy_username(self) -> None:
        e = self.selected_entry()
        if e and e.username:
            self.copy_requested.emit(e.username, "Username")

    def copy_totp(self) -> None:
        e = self.selected_entry()
        if e and e.totp:
            self.copy_requested.emit(totp.generate(e.totp), "2FA code")

    def open_url(self) -> None:
        e = self.selected_entry()
        if e and e.url:
            self.open_url_requested.emit(e.url)

    def show_large_type(self) -> None:
        e = self.selected_entry()
        if e and e.password:
            self.large_type_requested.emit(e.password, f"{e.title} - password")

    def clear(self) -> None:
        self.detail.clear()
        self.entries = []
        self.reports = {}
        self.report = None
        self.folders = []
        self.model.set_items([], {})
        self.search.clear()
        self._rebuild_sidebar()
        self.select_key(ALL_ITEMS)
