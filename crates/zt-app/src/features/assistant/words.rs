//! Zoni AI's own words, English and Vietnamese kept apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Settings,
    NewChat,
    Minimize,
    Close,
    Placeholder,
    Hello,
    Suggest3,
    Suggest4,
    PlanTitle,
    Run,
    Skip,
    AllowSession,
    Provider,
    Key,
    KeyHint,
    GetKey,
    Remember,
    RememberSub,
    RemoveKey,
    Model,
    LoadingModels,
    Warning,
    WarningBullets,
    Back,
    NoKey,
    LikeThis,
    TooManyImages,
    ImageTooBig,
    NotAnImage,
    Pictures,
    Remove,
    NoModel,
    BadKey,
    Limit,
    BadModel,
    ProviderBusy,
    Refused,
    Unreadable,
    Failed,
    Offline,
    TooManyRounds,
    Declined,
    McpSteps,
    McpWarning,
    McpMake,
    McpRenew,
    McpCopy,
    McpCopied,
    McpPrompt,
    McpWorking,
    McpConnected,
    McpDisconnected,
    McpPromptCopied,
    McpOff,
    McpLive,
    McpConnecting,
    McpSignIn,
    McpFailed,
    ViaMcp,
    ZoniDoing,
    ToMcp,
    McpListening,
    Stop,
    TabApiKey,
    TabMcp,
    Guide,
    AnalysisDisclaimer,
}

/// The 6-step Zoni guide for the AI panel, English and Vietnamese kept apart.
pub fn tour_steps(vietnamese: bool) -> [(&'static str, &'static str); 6] {
    if vietnamese {
        [
            (
                "Làm quen với Zoni AI",
                "Nhờ Zoni bằng ngôn ngữ tự nhiên để sắp xếp chart, giao diện, khung thời gian, workspace, chỉ báo hoặc viết code Pine. Zoni không bao giờ đặt lệnh.",
            ),
            (
                "Dùng API key của bạn",
                "Mở Cài đặt › Khoá API để chọn Claude, OpenAI hoặc Gemini rồi dán key. Key đi thẳng từ máy bạn tới nhà cung cấp, không qua ZoneTrading.",
            ),
            (
                "Kết nối qua link MCP",
                "Muốn dùng chính chat Claude hoặc ChatGPT của bạn? Mở Cài đặt › MCP, tạo link, chép câu lệnh mẫu và dán vào chat để điều khiển cửa sổ này.",
            ),
            (
                "Gửi ảnh mẫu cho Zoni",
                "Bấm nút + ở khung nhập để đính kèm tối đa 3 ảnh chụp. Zoni sẽ sắp xếp lại bố cục, giao diện, mã hoặc chỉ báo giống ảnh bạn gửi.",
            ),
            (
                "Xác nhận bước & Nút dừng",
                "Khi dùng API key, Zoni luôn liệt kê từng bước để bạn duyệt trước. Lúc Zoni đang làm hoặc suy nghĩ, bấm nút vuông Dừng để huỷ ngay lập tức.",
            ),
            (
                "Thu nhỏ, kéo thả & đổi cỡ",
                "Kéo thanh tiêu đề để di chuyển panel, kéo cạnh phải hoặc dưới để đổi kích thước, hoặc bấm Thu nhỏ thành vòng tròn nổi—bấm vòng tròn để mở lại.",
            ),
        ]
    } else {
        [
            (
                "Meet Zoni AI",
                "Ask Zoni in plain words to arrange your charts, theme, timeframes, workspaces, indicators, or write a Pine script. Zoni never places trades.",
            ),
            (
                "Use your own API key",
                "Open Settings › API key to choose Claude, OpenAI or Gemini and paste your key. Your key goes straight from this device to your provider—never to ZoneTrading.",
            ),
            (
                "Connect via MCP",
                "Prefer using your own Claude or ChatGPT chat? Open Settings › MCP, create a link, copy the ready-made prompt, and paste it into your chat to control this window.",
            ),
            (
                "Attach a reference image",
                "Click + in the composer to attach up to 3 screenshots. Zoni can recreate the layout, theme, symbols or indicators shown in your picture.",
            ),
            (
                "Review steps & Stop anytime",
                "With an API key, Zoni lists every step for your approval before acting. While Zoni is working or thinking, press the square Stop button to cancel immediately.",
            ),
            (
                "Minimize, drag & resize",
                "Drag the header to move the panel, drag its right or bottom edge to resize, or click Minimize to shrink Zoni into a floating circle—click the circle to reopen.",
            ),
        ]
    }
}

/// What the person pastes into their own chat, with the link, so it connects, says so in the
/// app and then keeps listening.
pub fn mcp_prompt(url: &str, vietnamese: bool) -> String {
    if vietnamese {
        format!(
            "Kết nối MCP ZoneTrading này: {url}\nSau khi kết nối, gọi send_message với nội dung \"Zoni đã kết nối\" để mình thấy trong app. Rồi gọi wait_for_message liên tục để nghe ô chat trong app và làm theo tin nhắn mình gõ ở đó."
        )
    } else {
        format!(
            "Connect this ZoneTrading MCP: {url}\nOnce connected, call send_message with \"Zoni is connected\" so I see it in the app. Then keep calling wait_for_message to listen to the app's chat and do what I type there."
        )
    }
}

pub fn text(word: Word, vietnamese: bool) -> &'static str {
    if vietnamese {
        vi(word)
    } else {
        en(word)
    }
}

fn en(word: Word) -> &'static str {
    match word {
        Word::Settings => "AI settings",
        Word::NewChat => "New chat",
        Word::Minimize => "Minimize",
        Word::Close => "Close",
        Word::Placeholder => "Ask Zoni to arrange the app…",
        Word::Hello => "Hi, I'm Zoni. Tell me how you want the app to look: theme, layouts, symbols, timeframes, workspaces, or a Pine indicator to write. I show you the steps and only act after you agree.",
        Word::Suggest3 => "New workspace “Scalping” with 1m and 5m",
        Word::Suggest4 => "Write a Pine EMA 20/50 cross indicator",
        Word::PlanTitle => "Zoni wants to",
        Word::Run => "Do it",
        Word::Skip => "Skip",
        Word::AllowSession => "Allow for this session, don't ask again",
        Word::Provider => "Provider",
        Word::Key => "API key",
        Word::KeyHint => "Paste your key",
        Word::GetKey => "Get key",
        Word::Remember => "Keep key on this device",
        Word::RememberSub => "Encrypted locally; off forgets the key when the app closes.",
        Word::RemoveKey => "Remove key",
        Word::Model => "Model",
        Word::LoadingModels => "Loading models…",
        Word::Warning => "Your key goes from this device straight to the provider you choose; ZoneTrading never receives it. Usage is billed to your provider account. Off: the key is forgotten when the app closes. On: it stays encrypted on this device; anyone using this device's account can use it. You are responsible for your key and what you ask; AI can be wrong, check each step before you confirm.",
        Word::WarningBullets => "• Key goes directly from this device to your provider—never to ZoneTrading.\n• Usage is billed to your provider account.\n• AI can make mistakes; review steps before confirming.",
        Word::Back => "Back to chat",
        Word::NoKey => "Add your API key in AI settings first.",
        Word::LikeThis => "Make my workspace look like this picture.",
        Word::TooManyImages => "Up to 3 pictures per message.",
        Word::ImageTooBig => "That picture is over 3.7 MB.",
        Word::NotAnImage => "Use a PNG, JPEG, WebP or GIF picture.",
        Word::Pictures => "pictures",
        Word::Remove => "Remove",
        Word::NoModel => "Choose a model in AI settings.",
        Word::BadKey => "The provider refused this key. Check it in AI settings.",
        Word::Limit => "The provider's limit or credit is used up. Try again later or check your account.",
        Word::BadModel => "This key cannot use the chosen model. Pick another one.",
        Word::ProviderBusy => "The provider is busy right now. Try again in a moment.",
        Word::Refused => "The model declined this request.",
        Word::Unreadable => "The provider's answer could not be read.",
        Word::Failed => "The request failed",
        Word::Offline => "Could not reach the provider. Check your connection.",
        Word::TooManyRounds => "That took too many steps; Zoni stopped. Ask again more simply.",
        Word::Declined => "Skipped",
        Word::McpSteps => "1. Create a link and add it as a custom connector in Claude or ChatGPT.\n2. Copy the prompt below and send it in your chat to connect.\n3. Keep this window open - your chat controls charts and never places trades.",
        Word::McpWarning => "Anyone with this link can control this window. Keep it private or renew it.",
        Word::McpMake => "Create link",
        Word::McpRenew => "New link",
        Word::McpCopy => "Copy",
        Word::McpCopied => "Copied",
        Word::McpPrompt => "Copy prompt",
        Word::McpWorking => "Your AI chat is working on it…",
        Word::McpConnected => "Your AI chat is connected through MCP.",
        Word::McpDisconnected => "Your AI chat stopped listening through MCP.",
        Word::McpPromptCopied => "Prompt copied",
        Word::McpOff => "Turn off",
        Word::McpLive => "Link ready: no AI chat is connected yet.",
        Word::McpConnecting => "Connecting…",
        Word::McpSignIn => "Sign in to make an MCP link.",
        Word::McpFailed => "The link could not be made. Try again.",
        Word::ViaMcp => "via MCP",
        Word::ZoniDoing => "Zoni is working:",
        Word::ToMcp => "to your chat",
        Word::McpListening => "Your chat is listening: messages typed here reach it.",
        Word::Stop => "Stop",
        Word::TabApiKey => "API key",
        Word::TabMcp => "MCP",
        Word::Guide => "Guide",
        Word::AnalysisDisclaimer => "AI-generated analysis for reference only, not investment advice.",
    }
}

fn vi(word: Word) -> &'static str {
    match word {
        Word::Settings => "Cài đặt AI",
        Word::NewChat => "Cuộc trò chuyện mới",
        Word::Minimize => "Thu nhỏ",
        Word::Close => "Đóng",
        Word::Placeholder => "Nhờ Zoni sắp xếp app…",
        Word::Hello => "Chào bạn, mình là Zoni. Bạn muốn app trông thế nào: giao diện, bố cục, mã, khung thời gian, workspace, hay cần viết một chỉ báo Pine? Mình sẽ liệt kê các bước và chỉ làm khi bạn đồng ý.",
        Word::Suggest3 => "Workspace “Scalping” với khung 1m và 5m",
        Word::Suggest4 => "Viết chỉ báo Pine giao cắt EMA 20/50",
        Word::PlanTitle => "Zoni muốn thực hiện",
        Word::Run => "Thực hiện",
        Word::Skip => "Bỏ qua",
        Word::AllowSession => "Cho phép cả phiên này, không hỏi lại",
        Word::Provider => "Nhà cung cấp",
        Word::Key => "API key",
        Word::KeyHint => "Dán key của bạn",
        Word::GetKey => "Lấy key",
        Word::Remember => "Lưu key trên máy này",
        Word::RememberSub => "Mã hoá cục bộ; tắt sẽ quên key khi đóng app.",
        Word::RemoveKey => "Xoá key",
        Word::Model => "Model",
        Word::LoadingModels => "Đang tải danh sách model…",
        Word::Warning => "Key đi thẳng từ máy bạn tới nhà cung cấp bạn chọn; ZoneTrading không bao giờ nhận key. Chi phí tính vào tài khoản nhà cung cấp của bạn. Tắt: key bị quên khi đóng app. Bật: key được mã hoá và lưu trên máy này; ai dùng tài khoản máy này đều dùng được. Bạn tự chịu trách nhiệm với key và nội dung yêu cầu; AI có thể sai, hãy xem từng bước trước khi xác nhận.",
        Word::WarningBullets => "• Key đi thẳng từ máy bạn tới nhà cung cấp, không qua ZoneTrading.\n• Chi phí tính vào tài khoản nhà cung cấp của bạn.\n• AI có thể sai; hãy kiểm tra các bước trước khi xác nhận.",
        Word::Back => "Quay lại chat",
        Word::NoKey => "Hãy thêm API key trong Cài đặt AI trước.",
        Word::LikeThis => "Làm workspace của mình giống ảnh này.",
        Word::TooManyImages => "Tối đa 3 ảnh mỗi tin nhắn.",
        Word::ImageTooBig => "Ảnh này lớn hơn 3,7 MB.",
        Word::NotAnImage => "Hãy dùng ảnh PNG, JPEG, WebP hoặc GIF.",
        Word::Pictures => "ảnh",
        Word::Remove => "Bỏ",
        Word::NoModel => "Hãy chọn model trong Cài đặt AI.",
        Word::BadKey => "Nhà cung cấp từ chối key này. Kiểm tra lại trong Cài đặt AI.",
        Word::Limit => "Đã hết hạn mức hoặc số dư của nhà cung cấp. Thử lại sau hoặc kiểm tra tài khoản.",
        Word::BadModel => "Key này không dùng được model đã chọn. Hãy chọn model khác.",
        Word::ProviderBusy => "Nhà cung cấp đang bận. Thử lại sau giây lát.",
        Word::Refused => "Model đã từ chối yêu cầu này.",
        Word::Unreadable => "Không đọc được câu trả lời của nhà cung cấp.",
        Word::Failed => "Yêu cầu thất bại",
        Word::Offline => "Không kết nối được nhà cung cấp. Kiểm tra mạng.",
        Word::TooManyRounds => "Việc này quá nhiều bước nên Zoni dừng lại. Hãy hỏi lại gọn hơn.",
        Word::Declined => "Đã bỏ qua",
        Word::McpSteps => "1. Tạo link và thêm làm custom connector trong Claude hoặc ChatGPT.\n2. Chép câu lệnh bên dưới và gửi trong chat để kết nối.\n3. Giữ cửa sổ này mở - chat chỉ sắp xếp chart, không bao giờ đặt lệnh.",
        Word::McpWarning => "Ai có link này đều điều khiển được cửa sổ này. Hãy giữ kín hoặc tạo link mới.",
        Word::McpMake => "Tạo link",
        Word::McpRenew => "Link mới",
        Word::McpCopy => "Sao chép",
        Word::McpCopied => "Đã chép",
        Word::McpPrompt => "Chép câu lệnh",
        Word::McpWorking => "Chat AI của bạn đang xử lý…",
        Word::McpConnected => "Chat AI của bạn đã kết nối qua MCP.",
        Word::McpDisconnected => "Chat AI của bạn đã ngắt kết nối MCP.",
        Word::McpPromptCopied => "Đã chép câu lệnh",
        Word::McpOff => "Tắt",
        Word::McpLive => "Link đã sẵn sàng: chưa có chat AI nào kết nối.",
        Word::McpConnecting => "Đang kết nối…",
        Word::McpSignIn => "Đăng nhập để tạo link MCP.",
        Word::McpFailed => "Không tạo được link. Thử lại nhé.",
        Word::ViaMcp => "qua MCP",
        Word::ZoniDoing => "Zoni đang làm:",
        Word::ToMcp => "gửi cho chat của bạn",
        Word::McpListening => "Chat của bạn đang nghe: tin gõ ở đây sẽ tới đó.",
        Word::Stop => "Dừng",
        Word::TabApiKey => "Khoá API",
        Word::TabMcp => "MCP",
        Word::Guide => "Hướng dẫn",
        Word::AnalysisDisclaimer => "Phân tích do AI tạo, chỉ mang tính tham khảo, không phải lời khuyên đầu tư.",
    }
}
