// Small line icons in a common 24-unit grid.
pub fn icon(name: &str) -> String {
    let path = match name {
        "pulse" => "M2 12h5l3-9 4 18 3-9h5",
        "upload" => "M12 16V3m-5 5 5-5 5 5M4 15v4q0 2 2 2h12q2 0 2-2v-4",
        "down" => "m6 9 6 6 6-6",
        "sample" => "M4 7l8-4 8 4-8 4zM4 12l8 4 8-4M4 17l8 4 8-4",
        "alert" => "M10 4Q12 1 14 4l8 14q1 3-2 3H4q-3 0-2-3zM12 9v4m0 4v.1",
        "check" => "m5 12 5 5 9-10",
        "file" => "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h4",
        "close" => "m6 6 12 12M6 18 18 6",
        "lock" => "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 5v2",
        "chart" => "M3 5h18M3 12h18M3 19h18M7 3v4m8 3v4m-5 3v4",
        "minus" => "M5 12h14",
        "plus" => "M5 12h14M12 5v14",
        "fit" => "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5",
        "cause" => "M9 15l6-6m-3-2 2-2a4 4 0 0 1 6 6l-3 3m-5 3-2 2a4 4 0 0 1-6-6l3-3",
        "list" => "M9 6h12M9 12h12M9 18h12M3 6h1m-1 6h1m-1 6h1",
        "matrix" => "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
        "settings" => "M3 7h3m4 0h11M3 17h10m4 0h4M6 5h4v4H6zM13 15h4v4h-4z",
        "export" => "M12 3v13m-5-5 5 5 5-5M4 16v5h16v-5",
        "trigger" => "M14 2 4 14h7l-1 8 10-13h-7z",
        "condition" => "M12 2 2 12l10 10 10-10zM9 12l2 2 4-4",
        "action" => "M6 3v18l14-9z",
        "auto" => "M3 4h6v6H3zM15 14h6v6h-6zM6 10v5q0 2 2 2h7M9 7h7q2 0 2 2v5",
        "bulb" => "M9 18v-2a7 7 0 1 1 6 0v2zM10 21h4",
        "arrow" => "M4 12h16m-6-6 6 6-6 6",
        "copy" => "M8 8h12v13H8zM4 16V3h12",
        "clock" => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 6v6l4 2",
        _ => "M12 3v10m-6-7a9 9 0 1 0 12 0",
    };
    format!(r#"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="{path}"/></svg>"#)
}
