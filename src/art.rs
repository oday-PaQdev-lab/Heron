pub fn print_banner() {
    // تعريف أكواد الألوان (256-color ANSI) لمظهر احترافي ومتدرج
    let border = "\x1b[38;5;39m";  // أزرق سماوي للإطار
    let c1 = "\x1b[38;5;196m";     // أحمر ناري (أعلى النص)
    let c2 = "\x1b[38;5;202m";     // برتقالي محمر
    let c3 = "\x1b[38;5;208m";     // برتقالي
    let c4 = "\x1b[38;5;214m";     // ذهبي/أصفر غامق
    let c5 = "\x1b[38;5;220m";     // أصفر مشرق (أسفل النص)
    let shadow = "\x1b[38;5;240m"; // رمادي للظلال
    let white = "\x1b[1;37m";      // أبيض عريض للنص الفرعي
    let reset = "\x1b[0m";         // إعادة ضبط اللون

    println!(
        r#"
    {border}╔══════════════════════════════════════════════════════════════╗{reset}
    {border}║{reset}                                                              {border}║{reset}
    {border}║{reset}      {c1}██{shadow}╗{reset}  {c1}██{shadow}╗{c1}███████{shadow}╗{c1}██████{shadow}╗{reset}  {c1}██████{shadow}╗{reset} {c1}███{shadow}╗{reset}   {c1}██{shadow}╗{reset}             {border}║{reset}
    {border}║{reset}      {c2}██{shadow}║{reset}  {c2}██{shadow}║{c2}██{shadow}╔════╝{c2}██{shadow}╔══{c2}██{shadow}╗{c2}██{shadow}╔═══{c2}██{shadow}╗{c2}████{shadow}╗{reset}  {c2}██{shadow}║{reset}             {border}║{reset}
    {border}║{reset}      {c3}███████{shadow}║{c3}█████{shadow}╗{reset}  {c3}██████{shadow}╔╝{c3}██{shadow}║{reset}   {c3}██{shadow}║{c3}██{shadow}╔{c3}██{shadow}╗{reset} {c3}██{shadow}║{reset}             {border}║{reset}
    {border}║{reset}      {c4}██{shadow}╔══{c4}██{shadow}║{c4}██{shadow}╔══╝{reset}  {c4}██{shadow}╔══{c4}██{shadow}╗{c4}██{shadow}║{reset}   {c4}██{shadow}║{c4}██{shadow}║╚{c4}██{shadow}╗{c4}██{shadow}║{reset}             {border}║{reset}
    {border}║{reset}      {c5}██{shadow}║{reset}  {c5}██{shadow}║{c5}███████{shadow}╗{c5}██{shadow}║{reset}  {c5}██{shadow}║╚{c5}██████{shadow}╔╝{c5}██{shadow}║{reset} ╚{c5}████{shadow}║{reset}             {border}║{reset}
    {border}║{reset}      {shadow}╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝ ╚═════╝ ╚═╝  ╚═══╝{reset}             {border}║{reset}
    {border}║{reset}                                                              {border}║{reset}
    {border}║{reset}           {c1}⚡{reset} {white}Heron Traffic Analyzer & Proxy{reset} {c1}⚡{reset}              {border}║{reset}
    {border}╚══════════════════════════════════════════════════════════════╝{reset}
    "#
    );
}

