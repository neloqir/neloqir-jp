# neloqir-jp

日本の業務・公共データを扱うための Rust ライブラリ集です（Neloqir Labs）。

| クレート | 内容 | 状態 |
|---|---|---|
| [`jp-corporate-number`](crates/jp-corporate-number) | 法人番号・インボイス登録番号の検証と正規化（`no_std`・依存なし） | 0.1.0 |
| [`jp-business-day`](crates/jp-business-day) | 祝日法に基づく祝日計算、銀行休業日、n営業日後・支払期日の計算 | 0.1.0 |
| [`gtfs-jp-validator`](crates/gtfs-jp-validator) | GTFS-JP 第4.0版（2026年3月）のバリデータ（ライブラリ + CLI） | 0.1.0 |
| [`elaws`](crates/elaws) | e-Gov 法令API v2 クライアントと法令標準XMLパーサー | 0.1.0 |
| [`nta-webapi`](crates/nta-webapi) | 国税庁の法人番号システム Web-API（v4）とインボイス公表システム Web-API（v1）のクライアント | 0.1.0 |
| [`jp-kinsoku`](crates/jp-kinsoku) | 禁則処理つきの日本語の折り返し（表示幅・ぶら下げ・追い出し） | 0.1.0 |
| [`jisx0213`](crates/jisx0213) | Shift_JIS-2004・EUC-JIS-2004・ISO-2022-JP-2004 の符号化・復号（CPython と全件一致） | 0.1.0 |

既存の OSS への改善パッチは [`patches/`](patches) にあります。

| 対象 | 内容 |
|---|---|
| [`zengin-fmt`](patches/zengin-fmt) | 全角カナ・ひらがなを全銀用の半角カナに変換する `kana` モジュール |
| [`jmaxml`](patches/jmaxml) | Rust 版の README（使い方）と、電文の概要を表示する example |

## 開発

```sh
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features
cargo fmt --all --check
```

最小対応 Rust バージョンは、`jp-corporate-number`・`jp-business-day`・`jp-kinsoku`・`jisx0213` が 1.75、`gtfs-jp-validator`・`elaws`・`nta-webapi` が 1.88 です（依存クレートの要件による）。

## 公開手順（crates.io）

依存関係のない順に公開します。

```sh
cargo publish -p jp-corporate-number
cargo publish -p jp-business-day
cargo publish -p gtfs-jp-validator
cargo publish -p elaws
cargo publish -p nta-webapi      # jp-corporate-number の公開後
cargo publish -p jp-kinsoku
cargo publish -p jisx0213
```

公開前に、各 `Cargo.toml` の `repository` を実際のリポジトリの URL に合わせてください（現在は `https://github.com/neloqir/neloqir-jp`）。

## パッチの送り方

```sh
git clone https://github.com/KotobaMedia/zengin-fmt.git && cd zengin-fmt
git checkout -b feat/zengin-kana
git am ../neloqir-jp/patches/zengin-fmt/0001-*.patch
git commit --amend --reset-author --no-edit   # 作者を自分にする
git push origin feat/zengin-kana               # フォークへ push して PR を作成
```

PR の説明文は各フォルダの `PR.md` にあります。jmaxml の Rust 版は `MIERUNE/jmaxml`（GitHub 上は `ciscorn/jmaxml` からも参照）です。

## ライセンス

MIT または Apache-2.0 のデュアルライセンスです。
