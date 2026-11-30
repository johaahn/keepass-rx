import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Page {
    id: otpPage
    allowedOrientations: defaultAllowedOrientations

    property var editor
    property var settings: editor.copy(editor.otp)
    property bool ready: false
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
        var next = editor.copy(settings);
        next[key] = value;
        publish(next);
    }

    function applyLink(link) {
        var result = keepassrx.previewOtp({ link: link });
        if (!result.ok) {
            linkError = result.error;
            return;
        }
        linkError = "";
        publish(editor.copy(result.settings));
        ready = false;
        secretField.text = settings.secret;
        issuerField.text = settings.issuer;
        accountField.text = settings.account;
        ready = true;
    }

    function refresh() {
        preview = settings.present && !settings.unreadable && settings.secret
            ? keepassrx.previewOtp(settings)
            : { ok: false, error: "" };
    }

    Component.onCompleted: {
        ready = true;
        refresh();
    }

    Timer {
        interval: 1000
        repeat: true
        running: otpPage.preview.ok === true
        onTriggered: otpPage.refresh()
    }

    RemorsePopup { id: remorse }

    SilicaFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        PullDownMenu {
            visible: otpPage.settings.present === true
            MenuItem {
                text: Tr.tr("Remove Code")
                onClicked: remorse.execute(Tr.tr("Removing code"), function () {
                    otpPage.editor.otp = { present: false };
                    otpPage.editor.otpEdited = true;
                    otpPage.editor.otpProblem = "";
                    pageStack.pop();
                })
            }
        }

        Column {
            id: column
            width: flick.width

            PageHeader {
                title: Tr.tr("Two-Factor Code")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                horizontalAlignment: Text.AlignHCenter
                visible: otpPage.preview.ok === true
                font.pixelSize: Theme.fontSizeHuge
                color: Theme.highlightColor
                text: otpPage.preview.code ? otpPage.preview.code : ""
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                horizontalAlignment: Text.AlignHCenter
                visible: otpPage.preview.ok === true
                color: Theme.secondaryColor
                text: Tr.tr("Valid for %1 seconds").arg(otpPage.preview.validFor ? otpPage.preview.validFor : "")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                visible: otpPage.preview.ok !== true && !!otpPage.preview.error
                color: Theme.errorColor
                text: otpPage.preview.error ? otpPage.preview.error : ""
            }

            PasswordField {
                id: secretField
                width: parent.width
                label: Tr.tr("Setup Key")
                placeholderText: Tr.tr("Key or otpauth:// link")
                description: otpPage.linkError !== "" ? otpPage.linkError
                    : Tr.tr("Enter the key the service shows when you turn on two-factor login, or paste its otpauth:// link.")
                errorHighlight: otpPage.linkError !== ""
                Component.onCompleted: text = otpPage.settings.secret ? otpPage.settings.secret : ""
                onTextChanged: {
                    var trimmed = text.trim();
                    if (trimmed.indexOf("otpauth://") === 0) {
                        otpPage.applyLink(trimmed);
                    } else {
                        otpPage.update("secret", text);
                    }
                }
            }

            ComboBox {
                width: parent.width
                label: Tr.tr("Type")
                currentIndex: otpPage.settings.kind === "steam" ? 1 : 0
                menu: ContextMenu {
                    MenuItem { text: Tr.tr("Standard (TOTP)") }
                    MenuItem { text: Tr.tr("Steam Guard") }
                }
                onCurrentIndexChanged: otpPage.update("kind", currentIndex === 1 ? "steam" : "totp")
            }

            TextField {
                id: issuerField
                width: parent.width
                visible: otpPage.settings.kind !== "steam"
                label: Tr.tr("Service")
                placeholderText: Tr.tr("Service")
                Component.onCompleted: text = otpPage.settings.issuer ? otpPage.settings.issuer : ""
                onTextChanged: otpPage.update("issuer", text)
            }

            TextField {
                id: accountField
                width: parent.width
                label: Tr.tr("Account")
                placeholderText: Tr.tr("Account")
                inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                Component.onCompleted: text = otpPage.settings.account ? otpPage.settings.account : ""
                onTextChanged: otpPage.update("account", text)
            }

            ExpandingSection {
                id: advanced
                title: Tr.tr("Advanced Settings")
                visible: otpPage.settings.kind !== "steam"

                content.sourceComponent: Column {
                    width: advanced.width

                    ComboBox {
                        width: parent.width
                        label: Tr.tr("Digits")
                        currentIndex: Math.max(0, otpPage.digitChoices.indexOf(String(otpPage.settings.digits)))
                        menu: ContextMenu {
                            MenuItem { text: "6" }
                            MenuItem { text: "7" }
                            MenuItem { text: "8" }
                        }
                        onCurrentIndexChanged: otpPage.update("digits", otpPage.digitChoices[currentIndex])
                    }

                    TextField {
                        width: parent.width
                        label: Tr.tr("Period in Seconds")
                        placeholderText: "30"
                        inputMethodHints: Qt.ImhDigitsOnly
                        validator: IntValidator { bottom: 1; top: 3600 }
                        text: otpPage.settings.period ? String(otpPage.settings.period) : "30"
                        onTextChanged: otpPage.update("period", text)
                    }

                    ComboBox {
                        width: parent.width
                        label: Tr.tr("Algorithm")
                        currentIndex: Math.max(0, otpPage.algorithmChoices.indexOf(otpPage.settings.algorithm))
                        menu: ContextMenu {
                            MenuItem { text: "SHA-1" }
                            MenuItem { text: "SHA-256" }
                            MenuItem { text: "SHA-512" }
                        }
                        onCurrentIndexChanged: otpPage.update("algorithm", otpPage.algorithmChoices[currentIndex])
                    }

                    Label {
                        x: Theme.horizontalPageMargin
                        width: parent.width - 2 * x
                        wrapMode: Text.Wrap
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.secondaryColor
                        text: Tr.tr("Most services use 6 digits, 30 seconds and SHA-1. Change these only if the service says so.")
                    }
                }
            }
        }

        VerticalScrollDecorator {}
    }
}
