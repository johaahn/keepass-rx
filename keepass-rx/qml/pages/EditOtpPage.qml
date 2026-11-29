import QtQuick 2.12
import QtQuick.Layouts 1.3
import Lomiri.Components 1.3

Page {
    id: otpPage
    property var editor
    property var settings: Object.assign({}, editor.otp)
    property bool ready: false
    property bool secretShown: false
    property bool advancedShown: false
    property var preview: ({ ok: false })
    property string linkError: ""
    readonly property var digitChoices: ["6", "7", "8"]
    readonly property var algorithmChoices: ["SHA1", "SHA256", "SHA512"]

    function publish(next) {
        next.present = true;
        next.unreadable = false;
        settings = next;
        editor.otp = next;
        editor.otpEdited = true;
        editor.otpProblem = "";
        refresh();
    }

    function update(key, value) {
        if (!ready || settings[key] === value) {
            return;
        }
        const next = Object.assign({}, settings);
        next[key] = value;
        publish(next);
    }

    function applyLink(link) {
        const result = keepassrx.previewOtp({ link: link });
        if (!result.ok) {
            linkError = result.error;
            return;
        }
        linkError = "";
        publish(Object.assign({}, result.settings));
        ready = false;
        secretField.text = settings.secret;
        issuerField.text = settings.issuer;
        accountField.text = settings.account;
        periodField.text = settings.period;
        ready = true;
    }

    function refresh() {
        preview = settings.present && !settings.unreadable && settings.secret
            ? keepassrx.previewOtp(settings)
            : { ok: false, error: "" };
    }

    function removeCode() {
        editor.otp = { present: false };
        editor.otpEdited = true;
        editor.otpProblem = "";
        pageStack.removePages(otpPage);
    }

    Component.onCompleted: {
        ready = true;
        refresh();
    }

    Timer {
        interval: 1000
        repeat: true
        running: otpPage.preview.ok
        onTriggered: otpPage.refresh()
    }

    header: PageHeader {
        id: header
        title: i18n.tr("Two-Factor Code")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                onTriggered: pageStack.removePages(otpPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Remove"
                text: i18n.tr("Remove Code")
                iconName: "delete"
                visible: otpPage.settings.present
                onTriggered: otpPage.removeCode()
            }
        ]
    }

    Flickable {
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        contentHeight: otpColumn.height + units.gu(4)
        clip: true

        Column {
            id: otpColumn
            x: units.gu(2)
            y: units.gu(2)
            width: parent.width - units.gu(4)
            spacing: units.gu(1)

            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                textSize: Label.XLarge
                visible: otpPage.preview.ok
                text: otpPage.preview.code || ""
            }

            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                visible: otpPage.preview.ok
                color: theme.palette.normal.backgroundSecondaryText
                text: i18n.tr("Valid for %1 seconds").arg(otpPage.preview.validFor || "")
            }

            Label {
                width: parent.width
                wrapMode: Text.WordWrap
                visible: !otpPage.preview.ok && !!otpPage.preview.error
                color: theme.palette.normal.negative
                text: otpPage.preview.error || ""
            }

            Label {
                text: i18n.tr("Setup Key")
            }

            TextField {
                id: secretField
                width: parent.width
                text: otpPage.settings.secret || ""
                placeholderText: i18n.tr("Key or otpauth:// link")
                echoMode: otpPage.secretShown ? TextInput.Normal : TextInput.Password
                inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                onTextChanged: {
                    if (text.trim().startsWith("otpauth://")) {
                        otpPage.applyLink(text.trim());
                    } else {
                        otpPage.update("secret", text);
                    }
                }

                secondaryItem: AbstractButton {
                    height: secretField.height
                    width: height
                    onClicked: otpPage.secretShown = !otpPage.secretShown

                    Icon {
                        anchors.centerIn: parent
                        width: units.gu(2.5)
                        height: width
                        name: otpPage.secretShown ? "view-off" : "view-on"
                    }
                }
            }

            Label {
                width: parent.width
                wrapMode: Text.WordWrap
                color: otpPage.linkError ? theme.palette.normal.negative : theme.palette.normal.backgroundSecondaryText
                text: otpPage.linkError || i18n.tr("Enter the key the service shows when you turn on two-factor login, or paste its otpauth:// link.")
            }

            OptionSelector {
                text: i18n.tr("Type")
                model: [i18n.tr("Standard (TOTP)"), i18n.tr("Steam Guard")]
                selectedIndex: otpPage.settings.kind === "steam" ? 1 : 0
                onSelectedIndexChanged: otpPage.update("kind", selectedIndex === 1 ? "steam" : "totp")
            }

            Label {
                text: i18n.tr("Service")
                visible: otpPage.settings.kind !== "steam"
            }

            TextField {
                id: issuerField
                width: parent.width
                visible: otpPage.settings.kind !== "steam"
                text: otpPage.settings.issuer || ""
                onTextChanged: otpPage.update("issuer", text)
            }

            Label {
                text: i18n.tr("Account")
            }

            TextField {
                id: accountField
                width: parent.width
                text: otpPage.settings.account || ""
                inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                onTextChanged: otpPage.update("account", text)
            }

            ListItem {
                x: -otpColumn.x
                width: otpPage.width
                height: advancedLayout.height
                visible: otpPage.settings.kind !== "steam"
                onClicked: otpPage.advancedShown = !otpPage.advancedShown

                ListItemLayout {
                    id: advancedLayout
                    title.text: i18n.tr("Advanced Settings")
                    subtitle.text: i18n.tr("%1 digits, every %2 seconds").arg(otpPage.settings.digits).arg(otpPage.settings.period)

                    Icon {
                        name: otpPage.advancedShown ? "up" : "down"
                        SlotsLayout.position: SlotsLayout.Trailing
                        width: units.gu(2.5)
                        height: units.gu(2.5)
                    }
                }
            }

            Column {
                width: parent.width
                spacing: units.gu(1)
                visible: otpPage.advancedShown && otpPage.settings.kind !== "steam"

                OptionSelector {
                    text: i18n.tr("Digits")
                    model: otpPage.digitChoices
                    selectedIndex: Math.max(0, otpPage.digitChoices.indexOf(String(otpPage.settings.digits)))
                    onSelectedIndexChanged: otpPage.update("digits", otpPage.digitChoices[selectedIndex])
                }

                Label {
                    text: i18n.tr("Period in Seconds")
                }

                TextField {
                    id: periodField
                    width: parent.width
                    text: otpPage.settings.period || "30"
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator { bottom: 1; top: 3600 }
                    onTextChanged: otpPage.update("period", text)
                }

                OptionSelector {
                    text: i18n.tr("Algorithm")
                    model: ["SHA-1", "SHA-256", "SHA-512"]
                    selectedIndex: Math.max(0, otpPage.algorithmChoices.indexOf(otpPage.settings.algorithm))
                    onSelectedIndexChanged: otpPage.update("algorithm", otpPage.algorithmChoices[selectedIndex])
                }

                Label {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: theme.palette.normal.backgroundSecondaryText
                    text: i18n.tr("Most services use 6 digits, 30 seconds and SHA-1. Change these only if the service says so.")
                }
            }
        }
    }
}
