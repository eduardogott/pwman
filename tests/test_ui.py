"""End-to-end UI tests (run headless with QT_QPA_PLATFORM=offscreen)."""

import time

import pytest

pytest.importorskip("PySide6")

from PySide6.QtCore import Qt  # noqa: E402
from PySide6.QtGui import QGuiApplication, QImage  # noqa: E402
from PySide6.QtWidgets import QApplication, QDialog  # noqa: E402

from conftest import FAST_KDF  # noqa: E402


@pytest.fixture(scope="module")
def app():
    return QApplication.instance() or QApplication([])


@pytest.fixture
def window(app, tmp_home, monkeypatch):
    import pwman.core.vault as vault_mod
    from pwman.config import AppConfig
    from pwman.ui import theme
    from pwman.ui.main_window import MainWindow

    monkeypatch.setattr(vault_mod, "DEFAULT_KDF", FAST_KDF)  # fast Argon2 for tests
    theme.apply(app, "light")
    win = MainWindow(AppConfig.load())
    win.show()
    yield win
    win.close()


def wait_until(cond, timeout=10.0):
    end = time.time() + timeout
    while time.time() < end:
        QApplication.processEvents()
        if cond():
            return True
        time.sleep(0.01)
    raise AssertionError("condition not met in time")


def create_vault(win, password="Velvet-Harbor-Quartz-Lantern7"):
    from pwman.ui.vault_dialogs import CreateVaultDialog

    dlg = CreateVaultDialog(win._suggest_new_path(), win._copy_recovery_key, win)
    dlg.show()
    dlg.fields.pw.setText(password)
    dlg.fields.confirm.setText(password)
    dlg.create_btn.click()
    wait_until(lambda: dlg.vault is not None)
    win._on_unlocked(dlg.vault)
    dlg.close()
    return dlg


def test_full_flow(window, tmp_home):
    from pwman.core.models import Entry, TotpConfig
    from pwman.core.vault import Vault

    assert window.unlock_page.welcome_box.isVisibleTo(window)
    dlg = create_vault(window)
    assert window.unlocked and window.stack.currentWidget() is window.vault_view

    entry = Entry(title="GitHub", username="me", password="Summer2024!",
                  totp=TotpConfig(secret="JBSWY3DPEHPK3PXP"))
    window.vault.add(entry)
    assert window.save()
    window.reload_view(entry.id)
    assert window.vault_view.selected_entry().id == entry.id
    assert window.vault_view.report.weak == [entry]
    assert window.vault_view.detail.totp_row.value.text().replace(" ", "").isdigit()

    # copy -> clipboard, then auto-clear
    window.vault.settings.clipboard_clear_seconds = 1
    window.vault_view.copy_password()
    assert QGuiApplication.clipboard().text() == "Summer2024!"
    wait_until(lambda: QGuiApplication.clipboard().text() == "", timeout=3)

    # lock wipes everything
    window.lock()
    assert window.vault is None and window.vault_view.model.rowCount() == 0
    assert window.stack.currentWidget() is window.unlock_page

    # wrong password, then right password
    window.unlock("wrong password")
    wait_until(lambda: window.unlock_page.error.isVisibleTo(window))
    assert "Incorrect" in window.unlock_page.error.text()
    window.unlock("Velvet-Harbor-Quartz-Lantern7")
    wait_until(lambda: window.unlocked)
    assert [e.title for e in window.vault.entries] == ["GitHub"]
    window.lock()

    # recovery key flow sets a new password
    key = dlg.recovery_key
    from pwman.ui.vault_dialogs import RecoverAccessDialog
    rec = RecoverAccessDialog(window.config.effective_vault_path, window)
    rec.show()
    rec.key_edit.setText(key.lower())
    rec.next_btn.click()
    wait_until(lambda: rec.stack.currentIndex() == 1)
    rec.fields.pw.setText("Another-Strong-Passphrase-99")
    rec.fields.confirm.setText("Another-Strong-Passphrase-99")
    rec.set_btn.click()
    wait_until(lambda: rec.result() == QDialog.Accepted)
    Vault.unlock(window.config.effective_vault_path, "Another-Strong-Passphrase-99")


def test_auto_lock(window):
    create_vault(window)
    window.activity.start(1)
    window.activity._timer.setInterval(100)
    wait_until(lambda: not window.unlocked, timeout=5)
    assert "inactivity" in window.unlock_page.subtitle.text()


def test_lock_closes_open_dialogs(window):
    from pwman.ui.entry_dialog import EntryDialog

    create_vault(window)
    dlg = EntryDialog(window.config, None, 365, window._reuse_lookup, window)
    dlg.show()
    window.lock()
    assert not dlg.isVisible()


def test_entry_dialog_totp_and_generator(window):
    from pwman.ui.entry_dialog import EntryDialog

    create_vault(window)
    dlg = EntryDialog(window.config, None, 365, window._reuse_lookup, window)
    dlg.show()
    dlg.totp_edit.setText("otpauth://totp/ACME:alice?secret=JBSWY3DPEHPK3PXP&issuer=ACME")
    assert dlg.title_edit.text() == "ACME" and dlg.username_edit.text() == "alice"
    assert dlg.save_btn.isEnabled()
    dlg.totp_edit.setText("not valid!")
    assert not dlg.save_btn.isEnabled()
    dlg.totp_edit.setText("JBSW Y3DP EHPK 3PXP")
    dlg.password_edit.setText("x7#Kp9!qLm2@")
    dlg._save()
    assert dlg.result() == QDialog.Accepted
    entry = dlg.build_entry()
    assert entry.title == "ACME" and entry.totp.secret == "JBSWY3DPEHPK3PXP"
    assert entry.password == "x7#Kp9!qLm2@" and entry.password_history == []


def test_qr_decoding(app):
    zxingcpp = pytest.importorskip("zxingcpp")
    from pwman.ui.services import decode_qr_codes

    uri = "otpauth://totp/Test:me?secret=JBSWY3DPEHPK3PXP&issuer=Test"
    img = zxingcpp.create_barcode(uri, zxingcpp.BarcodeFormat.QRCode).to_image(scale=6)
    raw = bytes(memoryview(img))
    h, w = memoryview(img).shape
    qimg = QImage(raw, w, h, w, QImage.Format_Grayscale8).copy()
    # put it on a larger, odd-width canvas so row padding is exercised
    canvas = QImage(w + 101, h + 50, QImage.Format_RGB32)
    canvas.fill(Qt.white)
    from PySide6.QtGui import QPainter
    p = QPainter(canvas)
    p.drawImage(37, 20, qimg)
    p.end()
    assert decode_qr_codes(canvas) == [uri]
    blank = QImage(200, 200, QImage.Format_RGB32)
    blank.fill(Qt.white)
    assert decode_qr_codes(blank) == []


def test_generator_dialog_respects_options(window):
    from pwman.ui.generator_dialog import GeneratorDialog

    dlg = GeneratorDialog(window.config, use_button=True, parent=window)
    panel = dlg.panel
    panel.len_spin.setValue(32)
    panel.class_widgets["symbols"][0].setChecked(False)
    panel.class_widgets["digits"][1].setValue(5)
    value = dlg.value()
    assert len(value) == 32 and value.isalnum() and sum(c.isdigit() for c in value) >= 5
    panel.class_widgets["digits"][1].setValue(40)  # impossible
    assert not panel.error.isHidden() and dlg.value() == ""
    assert window.config.generator["length"] == 32


def test_folders_tags_fields_and_large_type(window, monkeypatch):
    from pwman.core.models import CustomField, Entry
    from pwman.ui.entry_dialog import EntryDialog
    from pwman.ui.large_type import LargeTypeDialog, LargeTypeView, layout_rows
    from pwman.ui.vault_view import ALL_ITEMS, ENTRY_MIME

    create_vault(window)
    v = window.vault_view
    vault = window.vault

    # New folder via the main window (the name prompt is patched).
    monkeypatch.setattr(window, "_ask_text", lambda *a, **k: "Work/Servers")
    window.new_folder()
    assert "Work/Servers" in vault.all_folders()
    assert v.current_key() == ("folder", "Work/Servers")

    # A new entry defaults to the selected folder; tags and custom fields are saved.
    dlg = EntryDialog(window.config, None, 365, window._reuse_lookup, window,
                      folders=vault.all_folders(), tags=vault.all_tags(),
                      default_folder=v.current_folder())
    dlg.show()
    assert dlg.folder_combo.currentText() == "Work/Servers"
    dlg.title_edit.setText("Router")
    dlg.password_edit.setText("Ap9#kd!2Lq@x7Zm")
    dlg.tags_edit.setText("network, Home , network")
    row = dlg.fields_editor.add_row()
    row.name.setText("Admin PIN")
    row.value.setText("4321")
    row.hidden_btn.setChecked(True)
    dlg.fields_editor.add_row()  # empty rows are dropped
    entry = dlg.build_entry()
    dlg.close()
    assert entry.folder == "Work/Servers" and entry.tags == ["network", "Home"]
    assert entry.fields == [CustomField("Admin PIN", "4321", True)]
    vault.add(entry)
    vault.add(Entry(title="Personal mail", password="x"))
    window.save()
    window.reload_view(entry.id)

    # Folder filter includes sub-folders; tag filter; search matches folders/tags/field names.
    v.select_key(("folder", "Work"))
    assert [e.title for e in v.model.items] == ["Router"]
    v.select_key(("nofolder", ""))
    assert [e.title for e in v.model.items] == ["Personal mail"]
    v.select_key(("tag", "home"))
    assert [e.title for e in v.model.items] == ["Router"]
    v.select_key(ALL_ITEMS)
    v.search.setText("admin pin")
    assert [e.title for e in v.model.items] == ["Router"]
    v.search.setText("4321")  # hidden values are not searchable
    assert v.model.items == []
    v.search.clear()

    # Detail pane shows the hidden field masked, with chips for folder and tags.
    v.refresh(entry.id)
    labels = [w.value.text() for w in v.detail._field_rows if hasattr(w, "value")]
    assert labels and "4321" not in labels[0]
    assert v.detail.chips_box.isVisibleTo(v)

    # Drag & drop payload carries ids only; dropping moves the entry.
    mime = v.model.mimeData([v.model.index(v.model.row_of(entry.id))])
    assert bytes(mime.data(ENTRY_MIME)).decode() == entry.id
    v.move_requested.emit([entry.id], "")
    assert vault.get(entry.id).folder == ""

    # Rename / delete folders and tags.
    monkeypatch.setattr(window, "_ask_text", lambda *a, **k: "Job")
    window.rename_folder("Work")
    assert vault.all_folders() == ["Job", "Job/Servers"]
    from PySide6.QtWidgets import QMessageBox
    monkeypatch.setattr(QMessageBox, "question", lambda *a, **k: QMessageBox.Yes)
    window.delete_folder("Job")
    assert vault.all_folders() == []
    window.delete_tag("network")
    assert vault.get(entry.id).tags == ["Home"]

    # Large type: balanced rows and one cell per character.
    assert layout_rows(20) == 10 and layout_rows(12) == 12 and layout_rows(13) == 7
    view = LargeTypeView("Ab1!", 2000)
    assert view.per_row == 4 and view.rows == 1
    big = LargeTypeDialog("x" * 40, "Test", window)
    big.show()
    assert big.view.width() <= window.screen().availableGeometry().width()
    big.close()
    shown = []
    monkeypatch.setattr(LargeTypeDialog, "exec", lambda self: shown.append(self.view.text))
    v.select_entry(entry.id)
    v.show_large_type()
    assert shown == ["Ap9#kd!2Lq@x7Zm"]


def test_sidebar_new_folder_item_is_a_button(window):
    from PySide6.QtTest import QTest
    from pwman.ui.vault_view import ALL_ITEMS, NEW_FOLDER

    create_vault(window)
    v = window.vault_view
    asked = []
    v.new_folder_requested.disconnect()
    v.new_folder_requested.connect(lambda parent, ids: asked.append((parent, ids)))
    item = v._sidebar_items.get(NEW_FOLDER) or next(
        v.sidebar.topLevelItem(i) for i in range(v.sidebar.topLevelItemCount())
        if v.sidebar.topLevelItem(i).text(0).startswith("New folder"))
    rect = v.sidebar.visualItemRect(item)
    QTest.mouseClick(v.sidebar.viewport(), Qt.LeftButton, pos=rect.center())
    QApplication.processEvents()
    assert asked == [("", [])]
    assert v.current_key() == ALL_ITEMS
