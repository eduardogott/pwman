import pytest

from pwman.core import csv_io

CHROME = """name,url,username,password,note
github.com,https://github.com/login,alice,gh-pass,
,https://www.example.org/,bob,ex-pass,some note
"""

FIREFOX = """"url","username","password","httpRealm","formActionOrigin","guid","timeCreated","timeLastUsed","timePasswordChanged"
"https://accounts.google.com","carol@gmail.com","g-pass",,"https://accounts.google.com","{x}","1600000000000","1600000000000","1650000000000"
"""

BITWARDEN = """folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp
,1,login,Bank,,,0,https://bank.example,dave,b-pass,otpauth://totp/Bank:dave?secret=JBSWY3DPEHPK3PXP&issuer=Bank
,,login,Broken2FA,,,0,https://x.example,erin,x-pass,not-a-secret!!
"""

KEEPASS_SEMICOLON = """Title;Username;Password;URL;Notes
Router;admin;r-pass;http://192.168.0.1;
"""


def test_chrome():
    res = csv_io.parse_csv_text(CHROME)
    assert [(e.title, e.username, e.password) for e in res.entries] == [
        ("github.com", "alice", "gh-pass"), ("example.org", "bob", "ex-pass")]
    assert res.entries[1].notes == "some note"


def test_firefox_timestamps():
    [e] = csv_io.parse_csv_text(FIREFOX).entries
    assert e.title == "accounts.google.com" and e.password == "g-pass"
    assert e.password_changed_at.startswith("2022-04-15")
    assert e.created_at.startswith("2020-09-13")


def test_bitwarden_with_totp_and_warning():
    res = csv_io.parse_csv_text(BITWARDEN)
    bank, broken = res.entries
    assert bank.favorite and bank.totp.secret == "JBSWY3DPEHPK3PXP" and bank.totp.issuer == "Bank"
    assert broken.totp is None and len(res.warnings) == 1


def test_semicolon_delimiter():
    [e] = csv_io.parse_csv_text(KEEPASS_SEMICOLON).entries
    assert (e.title, e.username, e.password, e.url) == ("Router", "admin", "r-pass", "http://192.168.0.1")


def test_missing_password_column():
    with pytest.raises(ValueError):
        csv_io.parse_csv_text("a,b\n1,2\n")


def test_export_import_roundtrip():
    entries = csv_io.parse_csv_text(BITWARDEN).entries
    again = csv_io.parse_csv_text(csv_io.export_csv_text(entries)).entries
    assert [(e.title, e.password, e.favorite) for e in again] == [
        (e.title, e.password, e.favorite) for e in entries]
    assert again[0].totp == entries[0].totp


KEEPASSXC = '''"Group","Title","Username","Password","URL","Notes","TOTP","Icon","Last Modified","Created"
"Root/Work","VPN","me","v-pass","","","","0","2024-01-02T10:00:00Z","2023-01-02T10:00:00Z"
"Root/Personal/Banks","Bank","me","b-pass","","","","0","2024-01-02T10:00:00Z","2023-01-02T10:00:00Z"
'''

BITWARDEN_FIELDS = """folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp
Finance,,login,Card,,"PIN: 4321
Branch: Downtown",0,,,c-pass,
"""

ONEPASSWORD = """Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes
Mail,https://mail.example,me,m-pass,,,,"work, email",
"""


def test_keepassxc_groups_become_folders():
    vpn, bank = csv_io.parse_csv_text(KEEPASSXC).entries
    assert vpn.folder == "Work" and bank.folder == "Personal/Banks"
    assert bank.password_changed_at.startswith("2024-01-02")


def test_bitwarden_folder_and_custom_fields():
    [card] = csv_io.parse_csv_text(BITWARDEN_FIELDS).entries
    assert card.folder == "Finance"
    assert [(f.name, f.value, f.hidden) for f in card.fields] == [
        ("PIN", "4321", True), ("Branch", "Downtown", False)]


def test_tags_column():
    [mail] = csv_io.parse_csv_text(ONEPASSWORD).entries
    assert mail.tags == ["work", "email"]


def test_export_keeps_folders_tags_fields():
    entries = csv_io.parse_csv_text(BITWARDEN_FIELDS).entries
    entries[0].tags = ["money", "cards"]
    [again] = csv_io.parse_csv_text(csv_io.export_csv_text(entries)).entries
    assert again.folder == "Finance" and again.tags == ["money", "cards"]
    assert [(f.name, f.value) for f in again.fields] == [("PIN", "4321"), ("Branch", "Downtown")]
