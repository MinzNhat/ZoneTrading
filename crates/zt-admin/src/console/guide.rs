//! The journal of each page: Zoni goes from control to control and says what it is for. The texts
//! come from the launcher's old tour and from the notes that used to fill the pages.
use super::{Console, Page};
use crate::{
    product::Product,
    text::{fill, Language, Own},
};
use serde_json::json;
use zt_ui::components::{GuideStep, GuideWords, Mood};

/// The target that stands for the "?" button itself.
pub const GUIDE_BUTTON: &str = "?";

/// A text in Vietnamese and English.
type Both = (&'static str, &'static str);

struct Line {
    title: Both,
    text: Both,
    mood: Mood,
    /// The key of the control, `goto|<page>` for a row of the page list, or nothing.
    target: &'static str,
    /// Whether the guide offers to press it.
    action: bool,
}

const fn line(title: Both, text: Both, mood: Mood, target: &'static str, action: bool) -> Line {
    Line {
        title,
        text,
        mood,
        target,
        action,
    }
}

#[rustfmt::skip]
const SERVER: &[Line] = &[
    line(("Chào bạn, mình là Zoni!", "Hi, I'm Zoni!"), ("Mở app này là máy chủ và bản Web chạy theo, đóng app thì mọi người mất kết nối. Mình dẫn bạn qua từng việc, mất khoảng 2 phút.", "The host and the Web version run while this app is open; closing it disconnects everyone. I'll take you through each task, it takes about two minutes."), Mood::Wave, "", false),
    line(("Nối MT5 để có giá", "Connect MT5 for prices"), ("Biểu đồ cần ít nhất một tài khoản MT5 lấy dữ liệu.", "Charts need at least one MT5 account that brings data."), Mood::Point, "goto|mt5", true),
    line(("Tạo tài khoản cho người dùng", "Create accounts for your users"), ("Mỗi người một tài khoản. Bạn chọn họ xem nguồn nào và có được giao dịch không.", "One account per person. You choose which sources they see and whether they may trade."), Mood::Focused, "goto|users", true),
    line(("Mở cho người ở ngoài", "Open it to the outside"), ("Bật link tạm để thử, hoặc gắn tên miền để dùng lâu dài.", "Turn on a temporary link to try it, or use your own domain for good."), Mood::Curious, "goto|share", true),
    line(("Tạo app và gửi đi", "Make the apps and send them"), ("Một file cài cho Windows, một file APK cho Android. Cả hai đã biết sẵn địa chỉ của bạn.", "One Setup file for Windows and one APK for Android. Both already know your address."), Mood::Excited, "goto|apps", true),
    line(("Xong! Cần thì gọi mình", "Done! Call me any time"), ("Trang nào cũng có hướng dẫn riêng. Bấm dấu ? ở đây để mình chỉ từng nút.", "Every page has its own guide. Press this ? and I'll show you each control."), Mood::Celebrate, GUIDE_BUTTON, false),
];
#[rustfmt::skip]
const MT5: &[Line] = &[
    line(("Cài MT5 (nếu chưa có)", "Install MT5 (if needed)"), ("Mỗi tài khoản cần một MT5 riêng. Đã có MT5 trên máy thì app tạo một bản sao sạch, không chép mật khẩu hay EA. Chưa có thì app tải bản chính thức.", "Each account needs its own MT5. If one is installed, the app makes a clean copy without passwords or EAs. Otherwise it downloads the official one."), Mood::Point, "install.open", true),
    line(("Thêm tài khoản", "Add an account"), ("Nhập số tài khoản, mật khẩu và máy chủ của sàn. Mật khẩu được mã hoá và chỉ nằm trên máy này.", "Enter the login, password and broker server. The password is encrypted and stays on this PC."), Mood::Focused, "mt5.add", true),
    line(("Lấy giá hay giao dịch?", "Prices or trading?"), ("Khi thêm tài khoản bạn chọn vai trò. Dữ liệu: chỉ lấy giá. Giao dịch: chỉ nhận lệnh. Cả hai: làm cả hai việc. Nên để một tài khoản lấy giá, các tài khoản khác giao dịch.", "You choose a role when adding an account. Data: prices only. Trade: orders only. Both: everything. One account for prices and others for trading works well."), Mood::Thinking, "mt5.edit", false),
    line(("Kiểm tra đăng nhập", "Test the sign-in"), ("Chọn một dòng trong bảng rồi bấm Kiểm tra. Sai mật khẩu hay máy chủ sẽ được báo rõ.", "Choose a row in the table and press Test. It says what is wrong with the password or server."), Mood::Thinking, "mt5.test", false),
    line(("Chạy", "Start"), ("Bấm Chạy và đợi cột trạng thái chuyển xanh. Từ lúc đó biểu đồ có giá của tài khoản này.", "Press Start and wait for a green state. From then on charts have this account's prices."), Mood::Excited, "mt5.start", false),
    line(("Giao dịch nhiều tài khoản", "Trade several accounts"), ("Thêm từng tài khoản với vai trò Giao dịch. Mỗi tài khoản chạy một MT5 riêng, lệnh chỉ đi tới tài khoản được chọn.", "Add each one with the Trade role. Every account runs its own MT5 and an order only goes to the chosen one."), Mood::Proud, "mt5.add", false),
    line(("Sàn đặt tên mã khác?", "Different symbol names?"), ("XAUUSD.m hay GOLD thì khai báo ở đây, ví dụ XAUUSD=GOLD hoặc hậu tố \"m\", để bản vẽ dùng chung giữa các sàn.", "For names such as XAUUSD.m or GOLD, enter XAUUSD=GOLD or the suffix \"m\" here, so drawings work across brokers."), Mood::Wink, "mt5.map", false),
    line(("Bot và copy trade", "Bots and copy trading"), ("Bấm nút này để MT5 cho phép Python giao dịch. App sao lưu cài đặt và mở lại MT5 nếu cần.", "Press this to let Python trade through MT5. The app backs up the settings and restarts MT5 if needed."), Mood::Focused, "mt5.python_on", false),
    line(("Nhật ký Python", "The Python journal"), ("Mọi lần bật, tắt đều được ghi ở đây, kể cả khi MT5 tự tắt Algo Trading.", "Every change is listed here, also when MT5 turns Algo Trading off by itself."), Mood::Curious, "mt5.journal", true),
];
/// Only the connector links its accounts to a host.
#[rustfmt::skip]
const MT5_LINK: &[Line] = &[
    line(("Đưa lên ZoneTrading", "Bring it to ZoneTrading"), ("Tài khoản đang chạy sẽ tự hiện trên Web, app và điện thoại của bạn. Cột Kết nối cho biết đã nối chưa; tắt ở đây nếu không muốn dùng.", "A running account shows up on your Web, app and phone by itself. The Link column says whether it is linked; switch it off here if you do not want it."), Mood::Celebrate, "member.share", false),
];
#[rustfmt::skip]
const USERS: &[Line] = &[
    line(("Tạo tài khoản", "Create an account"), ("Nhập email và mật khẩu ban đầu rồi gửi cho người dùng. Một tài khoản dùng được cả Web, app và điện thoại.", "Enter an email and a first password and pass them on. One account works on the Web, the app and the phone."), Mood::Point, "user.new", true),
    line(("Nguồn giá và quyền giao dịch", "Sources and trading"), ("Chọn một người rồi bấm Sửa. Họ chỉ thấy nguồn bạn đánh dấu, và chỉ đặt lệnh vào MT5 của bạn khi bạn bật. MT5 riêng của họ không cần quyền này.", "Choose a person and press Edit. They only see the sources you mark, and only trade on your MT5 if you allow it. Their own MT5 does not need it."), Mood::Thinking, "user.edit", false),
    line(("Khoá tài khoản", "Lock an account"), ("Khoá là người đó bị đăng xuất ngay trên mọi thiết bị.", "Locking signs that person out everywhere at once."), Mood::Focused, "user.lock", false),
    line(("Khách và đăng ký", "Guests and registration"), ("Chọn có cho tự đăng ký và cho khách xem không. Khách chỉ giao dịch mô phỏng.", "Choose whether people may register and whether guests may look. Guests only trade on paper."), Mood::Curious, "user.policy_open", false),
];
#[rustfmt::skip]
const SHARE: &[Line] = &[
    line(("Link tạm để thử", "A temporary link to try"), ("Bật lên là có địa chỉ https ngay. Ai có link đều mở được trang đăng nhập. Link đổi sau mỗi lần bật, nên đừng dùng để phát app.", "You get an https address at once. Anyone with it can open the sign-in page. It changes every time, so do not hand out apps with it."), Mood::Point, "share.on", false),
    line(("Tên miền để dùng lâu dài", "A domain for good"), ("Địa chỉ không đổi, nên dùng khi phát app. Nhập tên miền của bạn vào đây.", "The address stays the same, so use it when you hand out apps. Enter your domain here."), Mood::Excited, "domain.open", false),
    line(("Tunnel Cloudflare", "Cloudflare tunnel"), ("Trong Cloudflare Zero Trust tạo tunnel, trỏ tên miền về http://localhost:{port}, rồi dán mã tunnel hoặc cả lệnh cài vào đây.", "In Cloudflare Zero Trust create a tunnel and point your domain at http://localhost:{port}. Paste its token, or the whole install command, here."), Mood::Focused, "domain.open", false),
    line(("Hoặc tự trỏ", "Or route it yourself"), ("Nếu bạn có reverse proxy riêng, chọn Tự trỏ tên miền và chuyển HTTPS về http://127.0.0.1:{port}.", "With your own reverse proxy, choose to route it yourself and pass HTTPS to http://127.0.0.1:{port}."), Mood::Thinking, "domain.open", false),
    line(("Có địa chỉ rồi thì tạo app", "Then make the apps"), ("Địa chỉ được ghi vào app lúc tạo. Đổi tên miền thì tạo và phát lại app.", "The address is written into the apps. After changing the domain, make and hand them out again."), Mood::Celebrate, "goto|apps", true),
];
#[rustfmt::skip]
const APPS: &[Line] = &[
    line(("App dùng ở đâu?", "Where will they work?"), ("Mọi nơi: cần link hoặc tên miền. Mạng nội bộ: thiết bị cùng mạng với máy này, nhớ đặt IP cố định. Máy này: để bạn chạy thử.", "Anywhere: needs a link or domain. Local network: devices on the same network; give this PC a fixed IP. This PC: for trying."), Mood::Thinking, "pick|app.place", false),
    line(("Tạo cả hai app", "Make both apps"), ("Bấm một lần là có file cài Windows và file APK, đã ghi sẵn địa chỉ của bạn.", "One press gives you the Windows Setup and the APK, both with your address inside."), Mood::Excited, "app.make|all", true),
    line(("App Windows", "The Windows app"), ("Chỉ một file cài. Phần quản lý MT5 đã nằm sẵn bên trong, người dùng không phải cài thêm gì.", "Just one Setup file. The MT5 manager is already inside, so users install nothing else."), Mood::Proud, "app.make|windows", false),
    line(("App điện thoại", "The phone app"), ("Gửi file APK, hoặc để người dùng quét mã QR bên dưới.", "Send the APK, or let people scan the QR code below."), Mood::Wink, "app.make|android", false),
    line(("Lấy file để gửi", "Get the files"), ("Hai file nằm trong thư mục này.", "Both files are in this folder."), Mood::Celebrate, "folder|apps", true),
];
#[rustfmt::skip]
const DATA: &[Line] = &[
    line(("Sao lưu ngay", "Back up now"), ("Một file ZIP có tài khoản, bản vẽ, workspace và cài đặt. Mật khẩu và khoá không nằm trong đó.", "One ZIP with accounts, drawings, workspaces and settings. Passwords and keys are left out."), Mood::Point, "data.backup", true),
    line(("Đặt lịch tự động", "Back up by itself"), ("Chọn giờ và số bản giữ lại. Nên lưu ở ổ đĩa khác.", "Choose the time and how many to keep. Another drive is best."), Mood::Proud, "data.schedule_open", false),
    line(("Khôi phục", "Restore"), ("Chọn một bản sao lưu, kể cả của ZoneTrading Server cũ. Máy chủ sẽ khởi động lại.", "Choose a backup, also one of the older ZoneTrading Server. The host starts again."), Mood::Focused, "data.choose", false),
    line(("Xuất và nhập", "Export and import"), ("Lấy riêng dữ liệu của một người, hoặc nhập lại từ file đã xuất.", "Take out one person's data, or bring an exported file back in."), Mood::Curious, "data.export_open", false),
];
#[rustfmt::skip]
const SETTINGS: &[Line] = &[
    line(("Cổng", "Port"), ("Giữ nguyên nếu không bị chương trình khác dùng.", "Keep it unless another program uses it."), Mood::Point, "set.open", false),
    line(("Ai truy cập được", "Who can reach it"), ("Bật LAN để thiết bị cùng mạng mở được. Khi đó nên tắt khách và dùng mật khẩu mạnh.", "LAN lets devices on the same network in. Turn guests off then and use strong passwords."), Mood::Thinking, "set.open", false),
    line(("Nguồn giá thêm", "More sources"), ("Binance và chứng khoán Việt Nam chỉ để xem. MT5 luôn bật.", "Binance and Vietnamese stocks are for viewing. MT5 is always on."), Mood::Wink, "set.open", false),
    line(("Nhớ lưu", "Save it"), ("Đổi cổng, mạng hay nguồn giá thì máy chủ cần khởi động lại.", "The host starts again after changes to the port, network or sources."), Mood::Excited, "set.open", false),
];
#[rustfmt::skip]
const LOGS: &[Line] = &[
    line(("Lọc theo mức", "Filter by level"), ("Có lỗi thì chọn ERROR trước.", "When something is wrong, start with ERROR."), Mood::Point, "pick|log.level", false),
    line(("Tìm theo chữ", "Search"), ("Gõ tên tài khoản hoặc mã. Dòng mới nhất ở trên cùng.", "Type an account or a symbol. The newest line is at the top."), Mood::Curious, "log.query", false),
    line(("Gửi cho người hỗ trợ", "Send it to support"), ("File nằm ở đây. Mật khẩu, khoá và token đã được che.", "The file is here. Passwords, keys and tokens are masked."), Mood::Proud, "folder|logs", true),
];
#[rustfmt::skip]
const SIGN_IN: &[Line] = &[
    line(("Chào bạn, mình là Zoni!", "Hi, I'm Zoni!"), ("Nối máy này với tài khoản ZoneTrading, rồi MT5 của bạn dùng được trên Web, app và điện thoại. Chỉ tài khoản của bạn thấy chúng.", "Link this PC to your ZoneTrading account, and your MT5 works on the Web, in the app and on the phone. Only your account sees it."), Mood::Wave, "", false),
    line(("Dán mã kết nối", "Paste a connection code"), ("Trong ZoneTrading mở Tài khoản & MT5, bấm Lấy mã rồi dán vào đây.", "In ZoneTrading open Accounts & MT5, press Get code and paste it here."), Mood::Wink, "member.open_code", false),
    line(("Hoặc đăng nhập", "Or sign in"), ("Với tài khoản có mật khẩu trên máy chủ tự host. Mật khẩu chỉ dùng một lần, không được lưu.", "For accounts with a password on a self-hosted server. The password is used once and not kept."), Mood::Point, "member.open", false),
];
#[rustfmt::skip]
const LINKED: &[Line] = &[
    line(("Máy này đã nối", "This PC is linked"), ("MT5 bạn thêm ở đây tự hiện trên Web, app và điện thoại. Chỉ tài khoản của bạn dùng được.", "MT5 accounts you add here show up on the Web, app and phone. Only your account can use them."), Mood::Proud, "", false),
    line(("Thêm MT5", "Add your MT5"), ("Nối bao nhiêu tài khoản cũng được xếp ở trang này.", "All your accounts are on this page."), Mood::Excited, "goto|mt5", true),
    line(("Để máy bật", "Keep this PC on"), ("Đóng cửa sổ này thì MT5 ngoại tuyến. Mở lại là tự nối, không cần làm gì thêm.", "Closing this window takes your MT5 offline. It links itself again when you open it."), Mood::Focused, "", false),
    line(("Đổi tài khoản", "Another account"), ("Đăng xuất ở đây. Các MT5 đã thêm vẫn giữ nguyên trên máy.", "Sign out here. The MT5 accounts stay set up on this PC."), Mood::Wink, "member.out", false),
];

impl Console {
    fn lines(&self) -> Vec<&'static Line> {
        let member = self.product == Product::Connector;
        let linked = self.get("member")["signedIn"] == json!(true);
        let lines = match self.page {
            Page::Account | Page::Sources if linked => LINKED,
            Page::Account | Page::Sources => SIGN_IN,
            Page::Server => SERVER,
            Page::Mt5 => MT5,
            Page::Users => USERS,
            Page::Share => SHARE,
            Page::Apps => APPS,
            Page::Data => DATA,
            Page::Settings => SETTINGS,
            Page::Logs => LOGS,
        };
        let more = if member && self.page == Page::Mt5 {
            MT5_LINK
        } else {
            &[]
        };
        lines.iter().chain(more).collect()
    }

    /// The journal of the open page.
    pub fn guide(&self) -> Vec<GuideStep> {
        let port = json!({ "port": self.get("domain")["port"] });
        let say = |(vi, en): Both| match self.language {
            Language::Vi => fill(vi, &port),
            Language::En => fill(en, &port),
        };
        let step = |line: &Line| GuideStep {
            title: say(line.title),
            text: say(line.text),
            mood: line.mood,
            action: line.action,
        };
        self.lines().into_iter().map(step).collect()
    }

    /// The key of the control a step of it is about.
    pub fn guide_target(&self, step: usize) -> &'static str {
        self.lines().get(step).map_or("", |line| line.target)
    }

    pub fn guide_words(&self) -> GuideWords {
        GuideWords {
            count: self.own(Own::GuideCount),
            skip: self.own(Own::GuideSkip),
            back: self.own(Own::Back),
            next: self.own(Own::GuideNext),
            done: self.own(Own::GuideDone),
            act: self.own(Own::GuideAct),
        }
    }
}
