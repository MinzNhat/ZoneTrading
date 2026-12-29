//! Texts this app owns. The console pages use keys such as `mt5.button.add`, kept with this app
//! in `resources/i18n/en.json` and `vi.json` (one file per language).
use serde_json::Value;
use std::collections::HashMap;

/// The console's words in `language`; a key Vietnamese lacks falls back to English.
pub fn dictionary(language: Language) -> HashMap<String, String> {
    let read =
        |text: &str| serde_json::from_str::<HashMap<String, String>>(text).unwrap_or_default();
    let mut words = read(include_str!("../resources/i18n/en.json"));
    if language == Language::Vi {
        words.extend(read(include_str!("../resources/i18n/vi.json")));
    }
    words
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
        }
    }

    pub fn own(self, text: Own) -> &'static str {
        let (vi, en) = text.both();
        match self {
            Self::Vi => vi,
            Self::En => en,
        }
    }
}

macro_rules! own {
    ($($name:ident: $vi:literal, $en:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Own { $($name),* }
        impl Own {
            fn both(self) -> (&'static str, &'static str) {
                match self { $(Self::$name => ($vi, $en)),* }
            }
        }
    };
}

own! {
    Starting: "Đang khởi động Core…", "Starting Core…";
    Taken: "ZoneTrading Admin đang chạy ở một cửa sổ khác.", "ZoneTrading Admin is already running in another window.";
    Missing: "Không tìm thấy Core đi kèm. Hãy cài lại ZoneTrading Admin.", "The Core that belongs to this app is missing. Install ZoneTrading Admin again.";
    Ended: "Core đã dừng. Dữ liệu vẫn còn nguyên.", "Core has stopped. Nothing was lost.";
    Again: "Chạy lại", "Start again";
    Apps: "App cho người dùng", "Apps for users";
    Minimize: "Thu nhỏ xuống khay", "Minimize to tray";
    MinimizeToTray: "Thu nhỏ xuống khay", "Minimize to tray";
    TrayOpen: "Mở cửa sổ", "Open window";
    TrayQuit: "Thoát", "Quit";
    Maximize: "Phóng to / thu lại", "Maximize / restore";
    Close: "Đóng", "Close";
    ThemeTip: "Sáng / tối", "Light / dark";
    QuitText: "Đóng app sẽ tắt máy chủ: Web, app và điện thoại của người dùng sẽ mất kết nối.", "Closing this app stops the host: the Web, apps and phones of your users lose their connection.";
    Quit: "Tắt máy chủ và đóng", "Stop the host and close";
    Back: "Quay lại", "Back";
    OpenWeb: "Mở bản Web", "Open the Web app";
    PublicAddress: "Địa chỉ công khai", "Public address";
    OnlyHere: "Chưa có, chỉ máy này mở được", "None yet: only this PC can open it";
    TunnelDiagnostic: "Chi tiết lỗi lưu/đọc tunnel", "Tunnel state I/O detail";
    TunnelRetrying: "Link tunnel được giữ; trạng thái hoặc log hiện chưa đọc/ghi được.", "The tunnel link is preserved; state or log I/O is currently unavailable.";
    QuickTitle: "Cách 1: link Cloudflare tạm thời", "Option 1: temporary Cloudflare link";
    DomainTitle: "Cách 2: tên miền của bạn", "Option 2: your own domain";
    DomainSetUp: "Cài đặt tên miền", "Set up the domain";
    DomainWay: "Kết nối", "Connection";
    DomainCloudflare: "Tunnel Cloudflare", "Cloudflare tunnel";
    DomainDirect: "Tự trỏ tên miền", "I route it myself";
    DomainName: "Tên miền", "Domain";
    DomainToken: "Mã tunnel", "Tunnel token";
    DomainTokenKept: "Đã lưu, để trống nếu không đổi", "Saved, leave empty to keep it";
    DomainAuto: "Tự bật tên miền khi mở app", "Turn the domain on when this app starts";
    SaveOn: "Lưu và bật", "Save and turn on";
    TurnOff: "Tắt", "Turn off";
    SwitchedOn: "Bật", "On";
    SwitchedOff: "Tắt", "Off";
    SwitchOn: "Bật nguồn này", "Switch on";
    SwitchOff: "Tắt nguồn này", "Switch off";
    StateOff: "Đã tắt", "Off";
    StateStarting: "Đang kết nối…", "Connecting…";
    StateOn: "Đang chạy", "On";
    StateError: "Lỗi", "Error";
    AppsAddress: "Địa chỉ ghi vào app", "Address in the apps";
    AppsNoAddress: "Chưa có. Bật link hoặc tên miền ở trang Chia sẻ, hoặc chọn Mạng nội bộ.", "None yet. Turn on a link or domain on the Sharing page, or choose Local network.";
    AppsPlace: "App dùng ở đâu", "Where the apps work";
    PlacePublic: "Mọi nơi", "Anywhere";
    PlaceLan: "Mạng nội bộ", "Local network";
    PlaceHere: "Máy này (chạy thử)", "This PC (to try)";
    AppsLanAsk: "Để app trong mạng nội bộ kết nối được, máy chủ phải nhận kết nối từ các máy cùng mạng và sẽ khởi động lại một lần. Windows có thể hỏi quyền tường lửa, hãy chọn Cho phép.", "For apps on the local network the host must accept connections from it, and restarts once. Windows may ask about the firewall: choose Allow.";
    AppsLanGo: "Bật và tạo app", "Turn on and make";
    MakeBoth: "Tạo cả hai app", "Make both apps";
    Guide: "Hướng dẫn", "Guide";
    GuideCount: "BƯỚC {n}/{total}", "STEP {n}/{total}";
    GuideNext: "Tiếp", "Next";
    GuideSkip: "Bỏ qua", "Skip";
    GuideDone: "Xong", "Done";
    GuideAct: "Làm ngay", "Do it now";
    LinkPage: "Tài khoản", "Account";
    LinkSignIn: "Đăng nhập", "Sign in";
    LinkServer: "Máy chủ", "Server";
    LinkGo: "Đăng nhập và nối máy này", "Sign in and link this PC";
    LinkCode: "Dùng mã kết nối", "Use a connection code";
    LinkCodeWhy: "Trong ZoneTrading mở Tài khoản & MT5, bấm Lấy mã rồi dán vào đây. Tài khoản đăng nhập bằng Google chỉ nối được bằng mã.", "In ZoneTrading open Accounts & MT5, press Get code and paste it here. Accounts that sign in with Google link only with a code.";
    LinkPasswordOnly: "Chỉ dành cho tài khoản có mật khẩu trên máy chủ tự host. Tài khoản Google: quay lại và dùng mã kết nối.", "Only for accounts with a password on a self-hosted server. Google accounts: go back and use a connection code.";
    LinkCodeLabel: "Mã kết nối", "Connection code";
    LinkCodeGo: "Nối bằng mã", "Link with the code";
    LinkState: "Trạng thái", "State";
    NotLinked: "Chưa nối", "Not linked";
    LinkedState: "Đã nối", "Linked";
    LinkAccounts: "MT5 đang nối", "MT5 linked";
    LinkManage: "Quản lý MT5", "Manage MT5";
    LinkOut: "Đăng xuất máy này", "Sign this PC out";
    LinkOutText: "Các MT5 trên máy này sẽ biến mất khỏi Web, app và điện thoại. Tài khoản MT5 ở đây vẫn giữ nguyên.", "The MT5 on this PC disappear from the Web, app and phone. They stay set up here.";
    LinkColumn: "Kết nối", "Link";
    PickRow: "Chọn một dòng để thao tác", "Pick a row to act on it";
    ListSearchHint: "Gõ để lọc danh sách", "Type to filter the list";
    ListAll: "Tất cả", "All";
    ListShown: "Đang hiện {shown}/{total}", "Showing {shown} of {total}";
    ListNothing: "Không có mục nào khớp bộ lọc.", "Nothing matches the filter.";
    ListClear: "Xoá bộ lọc", "Clear filter";
    UsersActive: "Đang hoạt động", "Active";
    UsersLocked: "Đã khoá", "Locked";
    UsersLive: "Được Live", "Live allowed";
    UsersHostData: "Cho đọc dữ liệu MT5 của host", "Read this host's MT5 data";
    Mt5Running: "Đang chạy", "Running";
    Mt5Stopped: "Đã dừng", "Stopped";
    Mt5Problem: "Có lỗi", "With errors";
    InstallsUsed: "Đang dùng", "In use";
    InstallsFree: "Chưa dùng", "Unused";
    LinkCard: "Kết nối với ZoneTrading", "Link to ZoneTrading";
    LinkOn: "Bật kết nối", "Turn the link on";
    LinkOff: "Tắt kết nối", "Turn the link off";
    LinkSources: "Nguồn dữ liệu", "Data sources";
    LinkSourcesWhy: "Bật nguồn dữ liệu công khai trên máy này để xem trên Web, app và điện thoại mà không cần máy chủ chính bật.", "Switch public market data sources on here to view them on Web, desktop and phone without needing the host to enable them.";
    LinkSourcesNeedSignIn: "Hãy nối tài khoản ở tab Tài khoản trước để bật và chia sẻ các nguồn dữ liệu này.", "Link your account on the Account tab first to turn on and share these data sources.";
    LinkGoAccount: "Đi tới Tài khoản", "Go to Account";
    LinkSourceAutoOn: "Tự bật khi mở: Đang bật", "Auto-start on launch: On";
    LinkSourceAutoOff: "Tự bật khi mở: Đang tắt", "Auto-start on launch: Off";
    QuitMember: "Đóng Connector thì MT5 của bạn sẽ ngoại tuyến trên Web, app và điện thoại.", "Closing the Connector takes your MT5 offline on the Web, app and phone.";
    QuitMemberGo: "Đóng", "Close";
    TakenMember: "ZoneTrading Connector đang chạy ở một cửa sổ khác.", "ZoneTrading Connector is already running in another window.";
    AppsTemporary: "Đây là link tạm thời: app sẽ mất kết nối khi link đổi. Nên dùng tên miền của bạn.", "This is a temporary link: the apps stop working when it changes. Prefer your own domain.";
    AppWeb: "Bản Web", "Web app";
    AppWindows: "App Windows", "Windows app";
    AppAndroid: "App điện thoại (Android)", "Phone app (Android)";
    AppNotIncluded: "Bản admin này chưa kèm app này.", "This admin build does not include this app.";
    MakeApp: "Tạo app", "Make the app";
    OpenAppsFolder: "Mở thư mục app", "Open the app folder";
    PhoneScan: "Quét bằng điện thoại để tải app", "Scan with a phone to get the app";
    CopyDownload: "Sao chép link tải", "Copy download link";
    PlatformsTitle: "Khởi động cùng app", "On start";
    DeleteName: "Nhập đúng tên để xác nhận", "Type the name to confirm";
    EmptyInstalls: "Không tìm thấy bản MT5 nào.", "No MT5 installation was found.";
    Working: "Đang xử lý…", "Working…";
    TestingMt5: "Đang kiểm tra kết nối MT5…", "Testing MT5 connection…";
    TestingShort: "Đang kiểm tra…", "Testing…";
    InstallingMt5: "Đang tải và cài đặt MT5…", "Downloading and installing MT5…";
    InstallingShort: "Đang cài đặt…", "Installing…";
    EditSettings: "Chỉnh sửa cài đặt", "Edit the settings";
    Saved: "Đã lưu.", "Saved.";
}

/// `{name}` in a text from Core stands for a value.
pub fn fill(text: &str, values: &Value) -> String {
    let mut text = text.to_string();
    if let Some(values) = values.as_object() {
        for (name, value) in values {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_string);
            text = text.replace(&format!("{{{name}}}"), &value);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values_take_their_places() {
        let values = json!({"name": "FTMO", "n": 3});
        assert_eq!(fill("{name}: {n} {other}", &values), "FTMO: 3 {other}");
    }

    #[test]
    fn en_and_vi_dictionaries_have_matching_keys_including_admin_apps() {
        let en = dictionary(Language::En);
        let vi = dictionary(Language::Vi);
        assert_eq!(en.len(), vi.len());
        for key in [
            "admin.apps.done",
            "admin.apps.making",
            "admin.apps.missing",
            "admin.apps.no_address",
            "admin.apps.no_lan",
            "admin.apps.android_address",
            "admin.domain.bad_address",
            "admin.domain.bad_token",
            "admin.domain.ended",
            "member.refused",
        ] {
            assert!(en.contains_key(key), "missing in en.json: {key}");
            assert!(vi.contains_key(key), "missing in vi.json: {key}");
        }
    }
}
