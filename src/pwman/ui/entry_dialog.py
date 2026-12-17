"""Add / edit entry dialog."""

from __future__ import annotations

import copy
from typing import Callable

from PySide6.QtCore import QStringListModel, Qt, QTimer, Signal
from PySide6.QtGui import QGuiApplication, QImage
from PySide6.QtWidgets import (
    QApplication, QCheckBox, QComboBox, QCompleter, QDialog, QFileDialog, QFormLayout,
    QFrame, QHBoxLayout, QInputDialog, QLineEdit, QPlainTextEdit, QScrollArea, QVBoxLayout,
    QWidget,
)

from ..config import AppConfig
from ..core import strength, totp
from ..core.csv_io import _title_from_url
from ..core.models import (
    CustomField, Entry, TotpConfig, normalize_folder, normalize_tags, now_iso,
)
from . import icons, theme
from .generator_dialog import GeneratorDialog
from .services import decode_qr_codes, grab_screens
from .widgets import (
    Dialog, PasswordEdit, StrengthMeter, TotpRing, button, label, set_invalid, tool_button,
)


class TagCompleter(QCompleter):
    """Completes the tag being typed after the last comma."""

    def __init__(self, tags: list[str], parent=None):
        super().__init__(QStringListModel(tags), parent)
        self.setCaseSensitivity(Qt.CaseInsensitive)
        self.setFilterMode(Qt.MatchStartsWith)

    def splitPath(self, path):  # noqa: N802
        return [path.split(",")[-1].strip()]

    def pathFromIndex(self, index):  # noqa: N802
        done = [t.strip() for t in self.widget().text().split(",")[:-1] if t.strip()]
        return ", ".join(done + [super().pathFromIndex(index)]) + ", "


class FieldEditorRow(QWidget):
    """One custom field in the entry dialog: name, value, hidden toggle, remove."""

    remove_requested = Signal(object)

    def __init__(self, cf: CustomField | None = None, parent=None):
        super().__init__(parent)
        lay = QHBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(6)
        self.name = QLineEdit()
        self.name.setPlaceholderText("Name, e.g. PIN")
        self.value = PasswordEdit("Value")
        self.hidden_btn = tool_button("lock", "Hidden: the value is masked, kept out of search and "
                                              "copied like a password", checkable=True)
        self.hidden_btn.toggled.connect(self.set_hidden)
        remove = tool_button("trash", "Remove this field")
        remove.clicked.connect(lambda: self.remove_requested.emit(self))
        lay.addWidget(self.name, 2)
        lay.addWidget(self.value, 3)
        lay.addWidget(self.hidden_btn)
        lay.addWidget(remove)
        if cf is not None:
            self.name.setText(cf.name)
            self.value.setText(cf.value)
        self.hidden_btn.setChecked(bool(cf and cf.hidden))
        self.set_hidden(bool(cf and cf.hidden))

    def set_hidden(self, hidden: bool) -> None:
        self.value.set_visible(not hidden)
        self.value.toggle_action.setVisible(hidden)
        self.hidden_btn.setIcon(icons.icon("lock", theme.colors()["accent"]) if hidden
                                else icons.icon("lock"))

    def field(self) -> CustomField | None:
        name, value = self.name.text().strip(), self.value.text()
        if not name and not value:
            return None
        return CustomField(name or "Field", value, self.hidden_btn.isChecked())


class CustomFieldsEditor(QWidget):
    changed = Signal()

    def __init__(self, fields: list[CustomField], parent=None):
        super().__init__(parent)
        lay = QVBoxLayout(self)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(6)
        self.rows_box = QVBoxLayout()
        self.rows_box.setSpacing(6)
        lay.addLayout(self.rows_box)
        self.add_btn = button("Add field", link=True, icon_name="plus",
                              tooltip="Add a PIN, security question, account number...")
        self.add_btn.clicked.connect(lambda: self.add_row(focus=True))
        lay.addWidget(self.add_btn, alignment=Qt.AlignLeft)
        self.rows: list[FieldEditorRow] = []
        for cf in fields:
            self.add_row(cf)

    def add_row(self, cf: CustomField | None = None, focus: bool = False) -> FieldEditorRow:
        row = FieldEditorRow(cf)
        row.remove_requested.connect(self._remove)
        self.rows.append(row)
        self.rows_box.addWidget(row)
        if focus:
            row.name.setFocus()
        self.changed.emit()
        return row

    def _remove(self, row: FieldEditorRow) -> None:
        self.rows.remove(row)
        row.setParent(None)
        row.deleteLater()
        self.changed.emit()

    def fields(self) -> list[CustomField]:
        return [f for f in (r.field() for r in self.rows) if f is not None]


class EntryDialog(Dialog):
    def __init__(self, config: AppConfig, entry: Entry | None, max_age_days: int,
                 reuse_lookup: Callable[[str, str | None], int], parent=None,
                 folders: list[str] = (), tags: list[str] = (), default_folder: str = ""):
        super().__init__(parent)
        self.config = config
        self.original = entry
        self.max_age_days = max_age_days
        self.reuse_lookup = reuse_lookup
        self._totp: TotpConfig | None = copy.deepcopy(entry.totp) if entry else None
        self._totp_error = ""
        self.setWindowTitle("Edit entry" if entry else "New entry")
        self.setMinimumWidth(560)

        root = QVBoxLayout(self)
        root.setContentsMargins(0, 0, 0, 16)
        root.setSpacing(12)
        # Everything except the buttons scrolls, so the dialog fits on small screens.
        self._content = QWidget()
        self._content.setObjectName("DetailContent")
        content = QVBoxLayout(self._content)
        content.setContentsMargins(22, 18, 22, 0)
        content.setSpacing(12)
        self._scroll = QScrollArea()
        self._scroll.setObjectName("DetailScroll")
        self._scroll.setWidgetResizable(True)
        self._scroll.setFrameShape(QFrame.NoFrame)
        self._scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self._scroll.setWidget(self._content)
        root.addWidget(self._scroll, 1)
        content.addWidget(label("Edit entry" if entry else "New entry", heading=True))

        form = QFormLayout()
        form.setLabelAlignment(Qt.AlignRight | Qt.AlignVCenter)
        form.setHorizontalSpacing(14)
        form.setVerticalSpacing(10)

        self.title_edit = QLineEdit()
        self.title_edit.setPlaceholderText("e.g. Gmail, Netflix, Bank")
        form.addRow("Name", self.title_edit)

        self.username_edit = QLineEdit()
        self.username_edit.setPlaceholderText("Username or e-mail")
        form.addRow("Username", self.username_edit)

        # password + generate
        self.password_edit = PasswordEdit("Password")
        gen_btn = button("Generate", icon_name="dice", tooltip="Open the password generator")
        gen_btn.clicked.connect(self._open_generator)
        pw_row = QHBoxLayout()
        pw_row.addWidget(self.password_edit, 1)
        pw_row.addWidget(gen_btn)
        form.addRow("Password", pw_row)
        self.meter = StrengthMeter()
        self.pw_feedback = label("", muted=True, wrap=True)
        self.caps_label = label("Caps Lock is on", error=True)
        self.caps_label.hide()
        self.password_edit.caps_lock_changed.connect(self.caps_label.setVisible)
        meter_box = QVBoxLayout()
        meter_box.setSpacing(2)
        meter_box.addWidget(self.meter)
        meter_box.addWidget(self.pw_feedback)
        meter_box.addWidget(self.caps_label)
        form.addRow("", meter_box)

        self.url_edit = QLineEdit()
        self.url_edit.setPlaceholderText("https://example.com")
        form.addRow("Website", self.url_edit)

        # 2FA
        self.totp_edit = QLineEdit()
        self.totp_edit.setPlaceholderText("Setup key or otpauth:// link (optional)")
        self.totp_edit.setFont(theme.monospace_font())
        scan_btn = tool_button("qr", "Scan a QR code that is visible on your screen")
        clip_btn = tool_button("clipboard", "Read a QR code from an image in the clipboard\n"
                                            "(tip: Win+Shift+S to snip the QR code first)")
        file_btn = tool_button("image", "Read a QR code from an image file")
        scan_btn.clicked.connect(self._scan_screen)
        clip_btn.clicked.connect(self._scan_clipboard)
        file_btn.clicked.connect(self._scan_file)
        totp_row = QHBoxLayout()
        totp_row.addWidget(self.totp_edit, 1)
        for b in (scan_btn, clip_btn, file_btn):
            totp_row.addWidget(b)
        form.addRow("2FA", totp_row)
        self.totp_preview = QWidget()
        prev = QHBoxLayout(self.totp_preview)
        prev.setContentsMargins(0, 0, 0, 0)
        self.totp_ring = TotpRing()
        self.totp_code = label("")
        self.totp_code.setFont(theme.monospace_font(13))
        self.totp_info = label("", muted=True)
        prev.addWidget(self.totp_ring)
        prev.addWidget(self.totp_code)
        prev.addWidget(self.totp_info, 1)
        self.totp_msg = label("", muted=True, wrap=True)
        totp_box = QVBoxLayout()
        totp_box.setSpacing(2)
        totp_box.addWidget(self.totp_preview)
        totp_box.addWidget(self.totp_msg)
        form.addRow("", totp_box)

        # folder + tags
        self.folder_combo = QComboBox()
        self.folder_combo.setEditable(True)
        self.folder_combo.setInsertPolicy(QComboBox.NoInsert)
        self.folder_combo.addItem("")
        for f in folders:
            self.folder_combo.addItem(icons.icon("folder"), f)
        self.folder_combo.lineEdit().setPlaceholderText("No folder")
        self.folder_combo.setToolTip("Pick a folder or type a new one. Use / for sub-folders, "
                                     "e.g. Work/Servers.")
        self.folder_combo.setMinimumContentsLength(12)
        self.folder_combo.setCurrentText(entry.folder if entry else default_folder)
        self.tags_edit = QLineEdit()
        self.tags_edit.setPlaceholderText("e.g. work, finance")
        self.tags_edit.setToolTip("Tags, separated by commas")
        self.tags_edit.setCompleter(TagCompleter(list(tags), self.tags_edit))
        org_row = QHBoxLayout()
        org_row.setSpacing(8)
        org_row.addWidget(self.folder_combo, 1)
        org_row.addWidget(label("Tags", muted=True))
        org_row.addWidget(self.tags_edit, 1)
        form.addRow("Folder", org_row)

        self.notes_edit = QPlainTextEdit()
        self.notes_edit.setPlaceholderText("Anything else you want to remember")
        self.notes_edit.setFixedHeight(80)
        form.addRow("Notes", self.notes_edit)

        self.fields_editor = CustomFieldsEditor(entry.fields if entry else [])
        self.fields_editor.changed.connect(self.refit)
        fields_label = label("Fields")
        fields_label.setToolTip("Custom fields: PINs, security questions, account numbers...\n"
                                "Mark a field hidden (lock icon) to mask it like a password.")
        form.addRow(fields_label, self.fields_editor)

        self.favorite_check = QCheckBox("Favorite")
        form.addRow("", self.favorite_check)
        content.addLayout(form)
        content.addStretch(1)

        self.error = label("", error=True, wrap=True)
        self.error.setContentsMargins(22, 0, 22, 0)
        self.error.hide()
        root.addWidget(self.error)

        buttons = QHBoxLayout()
        buttons.setContentsMargins(22, 0, 22, 0)
        buttons.addStretch(1)
        cancel = button("Cancel")
        self.save_btn = button("Save", primary=True)
        self.save_btn.setDefault(True)
        cancel.clicked.connect(self.reject)
        self.save_btn.clicked.connect(self._save)
        buttons.addWidget(cancel)
        buttons.addWidget(self.save_btn)
        root.addLayout(buttons)

        if entry:
            self.title_edit.setText(entry.title)
            self.username_edit.setText(entry.username)
            self.password_edit.setText(entry.password)
            self.url_edit.setText(entry.url)
            self.notes_edit.setPlainText(entry.notes)
            self.favorite_check.setChecked(entry.favorite)
            self.tags_edit.setText(", ".join(entry.tags))
            if entry.totp:
                self.totp_edit.setText(self._totp_display(entry.totp))
        self._original_totp_text = self.totp_edit.text()

        self.password_edit.textChanged.connect(self._update_strength)
        self.username_edit.textChanged.connect(self._update_strength)
        self.totp_edit.textChanged.connect(self._totp_changed)
        self._timer = QTimer(self)
        self._timer.timeout.connect(self._tick)
        self._timer.start(500)
        self._update_strength()
        self._totp_changed()
        self.title_edit.setFocus()

    # ------------------------------------------------------------------ sizing
    def showEvent(self, event):  # noqa: N802
        super().showEvent(event)
        self._fit()

    def refit(self) -> None:
        QTimer.singleShot(0, self._fit)

    def _fit(self) -> None:
        """Grow to show all fields, up to the screen height (then the form scrolls)."""
        lay = self._content.layout()
        width = self._scroll.viewport().width()
        need = (lay.totalHeightForWidth(width) if lay.hasHeightForWidth()
                else lay.totalSizeHint().height())
        chrome = self.height() - self._scroll.height()
        screen = self.screen().availableGeometry().height() if self.screen() else 900
        target = min(need + chrome + 4, screen - 60)
        if target > self.height():
            self.resize(self.width(), target)

    # ------------------------------------------------------------------ password
    def _open_generator(self) -> None:
        dlg = GeneratorDialog(self.config, use_button=True, parent=self)
        if dlg.exec() == QDialog.Accepted and dlg.value():
            self.password_edit.setText(dlg.value())
            self.password_edit.set_visible(True)

    def _update_strength(self) -> None:
        pw = self.password_edit.text()
        changed_at = self.original.password_changed_at if (
            self.original and pw == self.original.password) else now_iso()
        reused = self.reuse_lookup(pw, self.original.id if self.original else None) if pw else 0
        report = strength.evaluate(pw, changed_at=changed_at, max_age_days=self.max_age_days,
                                   reused_count=reused,
                                   user_inputs=(self.username_edit.text(), self.title_edit.text()))
        self.meter.set_report(report if pw else None)
        self.pw_feedback.setText(" ".join(report.feedback[:2]) if pw else "")
        self.refit()

    # ------------------------------------------------------------------ 2FA
    @staticmethod
    def _totp_display(cfg: TotpConfig) -> str:
        if (cfg.algorithm, cfg.digits, cfg.period) == ("SHA1", 6, 30):
            return " ".join(cfg.secret[i:i + 4] for i in range(0, len(cfg.secret), 4))
        return totp.to_otpauth_uri(cfg)

    def _totp_changed(self) -> None:
        text = self.totp_edit.text().strip()
        self._totp_error = ""
        if not text:
            self._totp = None
        elif self.original and self.original.totp and text == self._original_totp_text.strip():
            self._totp = copy.deepcopy(self.original.totp)
        else:
            try:
                self._totp = totp.parse_any(text)[0]
            except ValueError as exc:
                self._totp = None
                self._totp_error = str(exc)
        set_invalid(self.totp_edit, bool(self._totp_error))
        if self._totp_error:
            self.totp_msg.setText(self._totp_error)
            self.totp_msg.setProperty("error", True)
        else:
            self.totp_msg.setText("" if self._totp or text else
                                  "Paste the setup key a website shows when you enable two-factor "
                                  "authentication, or scan its QR code.")
            self.totp_msg.setProperty("error", False)
        self.totp_msg.style().unpolish(self.totp_msg)
        self.totp_msg.style().polish(self.totp_msg)
        self.totp_preview.setVisible(self._totp is not None)
        if self._totp and not self.username_edit.text() and self._totp.account:
            self.username_edit.setText(self._totp.account)
        if self._totp and not self.title_edit.text() and self._totp.issuer:
            self.title_edit.setText(self._totp.issuer)
        self.save_btn.setEnabled(not self._totp_error)
        self._tick()
        self.refit()

    def _tick(self) -> None:
        if not self._totp:
            return
        try:
            code = totp.generate(self._totp)
        except ValueError:
            return
        self.totp_code.setText(totp.format_code(code))
        self.totp_ring.set_time(totp.seconds_remaining(self._totp), self._totp.period)
        bits = []
        if self._totp.issuer:
            bits.append(self._totp.issuer)
        if (self._totp.algorithm, self._totp.digits, self._totp.period) != ("SHA1", 6, 30):
            bits.append(f"{self._totp.algorithm}, {self._totp.digits} digits, {self._totp.period}s")
        self.totp_info.setText("  ·  ".join(bits) if bits else "Code preview - check it matches the website")

    def _use_qr_texts(self, texts: list[str]) -> None:
        candidates: list[tuple[str, TotpConfig]] = []
        for text in texts:
            try:
                for cfg in totp.parse_any(text):
                    name = " - ".join(p for p in (cfg.issuer, cfg.account) if p) or "Unnamed account"
                    candidates.append((name, cfg))
            except ValueError:
                continue
        if not candidates:
            msg = ("A QR code was found, but it is not a 2FA setup code." if texts
                   else "No QR code found. Make sure the whole QR code is visible and not too small.")
            self.totp_msg.setText(msg)
            return
        chosen = candidates[0][1]
        if len(candidates) > 1:
            names = [n for n, _ in candidates]
            name, ok = QInputDialog.getItem(self, "Choose account",
                                            "Several 2FA accounts were found. Which one is this entry?",
                                            names, 0, False)
            if not ok:
                return
            chosen = candidates[names.index(name)][1]
        self.totp_edit.setText(totp.to_otpauth_uri(chosen))

    def _scan_screen(self) -> None:
        windows = [w for w in QApplication.topLevelWidgets() if w.isVisible()]
        for w in windows:
            w.setWindowOpacity(0.0)
        QApplication.processEvents()

        def grab():
            try:
                texts = [t for img in grab_screens() for t in decode_qr_codes(img)]
            finally:
                for w in windows:
                    w.setWindowOpacity(1.0)
            self._use_qr_texts(texts)

        QTimer.singleShot(350, grab)

    def _scan_clipboard(self) -> None:
        image = QGuiApplication.clipboard().image()
        if image.isNull():
            self.totp_msg.setText("The clipboard has no image. Snip the QR code first "
                                  "(Windows: Win+Shift+S), then click this button again.")
            return
        self._use_qr_texts(decode_qr_codes(image))

    def _scan_file(self) -> None:
        path, _ = QFileDialog.getOpenFileName(self, "Open QR code image", "",
                                              "Images (*.png *.jpg *.jpeg *.bmp *.gif *.webp)")
        if path:
            self._use_qr_texts(decode_qr_codes(QImage(path)))

    # ------------------------------------------------------------------ save
    def _save(self) -> None:
        title = self.title_edit.text().strip() or _title_from_url(self.url_edit.text().strip())
        if not title:
            self.error.setText("Please give this entry a name.")
            self.error.show()
            set_invalid(self.title_edit, True)
            self.title_edit.setFocus()
            return
        if self._totp_error:
            return
        self.title_edit.setText(title)
        self.accept()

    def apply_to(self, entry: Entry) -> None:
        entry.title = self.title_edit.text().strip()
        entry.username = self.username_edit.text().strip()
        entry.set_password(self.password_edit.text())
        entry.url = self.url_edit.text().strip()
        entry.notes = self.notes_edit.toPlainText()
        entry.totp = self._totp
        entry.favorite = self.favorite_check.isChecked()
        entry.folder = normalize_folder(self.folder_combo.currentText())
        entry.tags = normalize_tags(self.tags_edit.text())
        entry.fields = self.fields_editor.fields()
        entry.touch()

    def build_entry(self) -> Entry:
        entry = Entry(title="")
        entry.password = self.password_edit.text()
        self.apply_to(entry)
        return entry

    def done(self, result):  # noqa: D401 - Qt override
        self._timer.stop()
        super().done(result)
