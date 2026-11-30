import QtQuick 2.12
import Lomiri.Components 1.3
import keepassrx 1.0

Item {
    id: state
    visible: false
    property var entry
    property Item page

    property var urls: entry ? (entry.urls || [entry.url || ""]).slice() : []
    property alias tagList: tagList
    property bool expires: !!(entry && entry.expires)
    property date expiryTime: entry && entry.expiryTime ? new Date(entry.expiryTime) : new Date()
    property var otp: entry && entry.otp || ({ present: false })
    property bool otpEdited: !!(entry && entry.otp && entry.otp.edited)
    property var icon: entry && entry.icon || ({ kind: "builtin", id: "0", path: "" })
    property bool iconEdited: !!(entry && entry.icon && entry.icon.edited)
    property var attachments: entry ? (entry.attachments || []).slice() : []

    property string otpProblem: ""
    property var attachmentErrors: ({})
    property string otpCode: ""

    function openPage(name) {
        pageStack.addPageToNextColumn(page, Qt.resolvedUrl("../pages/" + name), { editor: state });
    }

    function iconSource(choice) {
        return choice && root.iconSource(choice.path, choice.kind === "builtin")
            || Qt.resolvedUrl("../../assets/placeholder.png");
    }

    function collect(values) {
        if (entry && entry.newIn) {
            values.newIn = entry.newIn;
        }
        values.urls = urls;
        values.tags = tagList.line();
        values.expires = expires;
        values.expiryTime = expiryTime.toISOString();
        values.attachments = attachments;
        if (otpEdited) {
            values.otp = otp;
        }
        if (iconEdited) {
            values.icon = icon;
        }
        return values;
    }

    function clear() {
        urls = [];
        tagList.load("", []);
        otp = { present: false };
        otpEdited = false;
        iconEdited = false;
        attachments = [];
        otpCode = "";
    }

    function showProblems(problems) {
        otpProblem = "";
        const errors = {};
        for (const problem of problems) {
            if (problem.part === "otp") {
                otpProblem = problem.message;
            } else if (problem.part === "attachment") {
                errors[problem.index] = problem.message;
            }
        }
        attachmentErrors = errors;
        return otpProblem !== "" || Object.keys(errors).length > 0;
    }

    function updateCode() {
        if (!otp.present || otp.unreadable) {
            otpCode = "";
            return;
        }
        const preview = keepassrx.previewOtp(otp);
        otpCode = preview.ok ? preview.code : "";
    }

    onEntryChanged: tagList.load(entry && entry.tags || "", entry && entry.knownTags || [])
    onOtpChanged: updateCode()

    RxUiTagList {
        id: tagList
    }

    Timer {
        interval: 1000
        repeat: true
        running: !!state.otp.present && Qt.application.active
        onTriggered: state.updateCode()
    }
}
