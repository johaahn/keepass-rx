import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Item {
    id: state
    visible: false

    property var entry
    property var urls: entry && entry.urls ? entry.urls.slice() : [entry && entry.url ? entry.url : ""]
    property alias tagList: tagList
    property bool expires: entry ? entry.expires === true : false
    property date expiryTime: entry && entry.expiryTime ? new Date(entry.expiryTime) : new Date()
    property var otp: entry && entry.otp ? entry.otp : { present: false }
    property bool otpEdited: entry && entry.otp ? entry.otp.edited === true : false
    property var icon: entry && entry.icon ? entry.icon : { kind: "builtin", id: "0", path: "" }
    property bool iconEdited: entry && entry.icon ? entry.icon.edited === true : false
    property var attachments: entry && entry.attachments ? entry.attachments.slice() : []

    property string otpProblem: ""
    property var attachmentErrors: ({})
    property string otpCode: ""

    function copy(source) {
        var result = {};
        for (var key in source) {
            result[key] = source[key];
        }
        return result;
    }

    function iconSource(choice) {
        return choice && applicationWindow.iconSource(choice.path, choice.kind === "builtin")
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
        var errors = {};
        var found = false;
        for (var i = 0; i < problems.length; i++) {
            if (problems[i].part === "otp") {
                otpProblem = problems[i].message;
                found = true;
            } else if (problems[i].part === "attachment") {
                errors[problems[i].index] = problems[i].message;
                found = true;
            }
        }
        attachmentErrors = errors;
        return found;
    }

    function liveAttachments() {
        var count = 0;
        for (var i = 0; i < attachments.length; i++) {
            if (attachments[i].state !== "removed") {
                count++;
            }
        }
        return count;
    }

    function updateCode() {
        if (!otp.present || otp.unreadable) {
            otpCode = "";
            return;
        }
        var preview = keepassrx.previewOtp(otp);
        otpCode = preview.ok ? preview.code : "";
    }

    onEntryChanged: tagList.load(entry && entry.tags ? entry.tags : "", entry && entry.knownTags ? entry.knownTags : [])
    onOtpChanged: updateCode()

    RxUiTagList {
        id: tagList
    }

    Timer {
        interval: 1000
        repeat: true
        running: state.otp.present === true && Qt.application.active
        onTriggered: state.updateCode()
    }
}
