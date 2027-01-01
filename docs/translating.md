# Translating Plinth

Plinth speaks ten languages: English, Spanish, Brazilian Portuguese, French, German, Polish, Russian,
Simplified Chinese, Japanese and Korean. English is the original. The others were written from it, read back
into English without the original in view, and corrected where the two did not say the same. **No native
speaker has read them, except the Spanish,** so a correction is welcome in any of them.

- [Propose a correction](#propose-a-correction)
- [How each one speaks](#how-each-one-speaks)
- [The words](#the-words)
- [What stays as it is](#what-stays-as-it-is)

## Propose a correction

[Open an issue](https://github.com/thenullstackdeveloper/plinth/issues/new) with the text you see, the one
you would write and, if it is not plain, why. You do not need to know where it is in the code.

An issue is enough: [the code takes no contributions for now](roadmap.md). This is where each text is:

| What you read | Where it is |
|---|---|
| Plinth settings, the panel and the import window | `ui/src/texts/<language>/` |
| The tray, the titles, the dialogs and the reasons of an error | `crates/plinth-tauri/src/say/<language>.rs` |
| The buttons of the templates Plinth brings | `crates/plinth-tauri/bundled-templates/` |
| What an import adds to a template | `crates/plinth-infra/src/streamdeck/words.rs` |
| What a widget says of itself and of its settings | `plugins/<widget>/plugin.json` |

The words the tray and the settings share are in both, in the same letters. After a change they are written
again, and the tests check that every value is said and that every text is seen whole:

```bash
PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --features plinth-application/testing --test generated
cargo test -p plinth-tauri --features plinth-application/testing
pnpm --dir ui test
pnpm --dir ui e2e
```

A text is as long as it has to be to say what it says: the settings window grows with it, both ways, up to
the room of the display. Where there is no more room it scrolls. The panel, its cards and the tray do not grow.

## How each one speaks

| Language | It speaks to you as |
|---|---|
| Spanish | `tú`, in words that serve Spain and America |
| Brazilian Portuguese | `você` |
| French | `vous` |
| German | `du` |
| Polish | `ty`, never marking your gender |
| Russian | `ты`, never marking your gender |
| Simplified Chinese | `你`, or nobody |
| Japanese | `です` and `ます`, and nouns on buttons |
| Korean | `해요`, and nouns on buttons |

A name that comes from outside, of a template, a program or a display, stays as it is: the sentence is built
so that it needs no ending, no article and no particle that depends on it.

## The words

One word for each thing, everywhere. The size of the keys of the panel is said with the word for a button in
the languages where a key is only the one of a keyboard.

| English | Spanish | Portuguese | French | German |
|---|---|---|---|---|
| panel | panel | painel | panneau | Panel |
| template | plantilla | modelo | modèle | Vorlage |
| button | botón | botão | bouton | Button |
| key | tecla | tecla | touche | Taste |
| shortcut | atajo | atalho | raccourci | Tastenkürzel |
| page | página | página | page | Seite |
| folder | carpeta | pasta | dossier | Ordner |
| sidebar | barra lateral | barra lateral | barre latérale | Seitenleiste |
| launcher | programa o enlace | programa ou link | lanceur | Verknüpfung |
| lock | bloquear | bloquear | verrouiller | sperren |
| unlock | desbloquear | desbloquear | déverrouiller | entsperren |
| hold | mantener | manter pressionado | touche maintenue | halten |
| loop | bucle | loop | boucle | Schleife |
| theme | tema | tema | thème | Design |
| display | pantalla | monitor | écran | Bildschirm |
| settings | ajustes | configurações | paramètres | Einstellungen |
| tray | bandeja | bandeja do sistema | zone de notification | Infobereich |
| profile | perfil | perfil | profil | Profil |
| gesture | gesto | gesto | geste | Geste |
| tap | toque | toque | appui | Tippen |
| long press | pulsación larga | toque longo | appui long | langes Drücken |
| double tap | doble toque | toque duplo | double appui | doppeltes Tippen |
| macro | macro | macro | macro | Makro |
| step | paso | passo | étape | Schritt |
| widget | widget | widget | widget | Widget |
| plugin | plugin | plugin | plugin | Plugin |

| English | Polish | Russian | Chinese |
|---|---|---|---|
| panel | panel | панель | 面板 |
| template | szablon | шаблон | 模板 |
| button | przycisk | кнопка | 按钮 |
| key | klawisz | клавиша | 按键 |
| shortcut | skrót | сочетание клавиш | 快捷键 |
| page | strona | страница | 页面 |
| folder | folder | папка | 文件夹 |
| sidebar | pasek boczny | боковая панель | 侧边栏 |
| launcher | program lub link | ярлык | 快捷方式 |
| lock | zablokuj | заблокировать | 锁定 |
| unlock | odblokuj | разблокировать | 解锁 |
| hold | przytrzymanie | удерживать | 按住 |
| loop | pętla | цикл | 循环 |
| theme | motyw | тема | 主题 |
| display | ekran | монитор | 显示器 |
| settings | ustawienia | настройки | 设置 |
| tray | zasobnik | трей | 托盘 |
| profile | profil | профиль | 配置文件 |
| gesture | gest | жест | 手势 |
| tap | stuknięcie | касание | 点按 |
| long press | długie naciśnięcie | долгое нажатие | 长按 |
| double tap | podwójne stuknięcie | двойное касание | 双击 |
| macro | makro | макрос | 宏 |
| step | krok | шаг | 步骤 |
| widget | widget | виджет | 小组件 |
| plugin | wtyczka | плагин | 插件 |

| English | Japanese | Korean |
|---|---|---|
| panel | パネル | 패널 |
| template | テンプレート | 템플릿 |
| button | ボタン | 버튼 |
| key | キー | 키 |
| shortcut | ショートカット | 단축키 |
| page | ページ | 페이지 |
| folder | フォルダー | 폴더 |
| sidebar | サイドバー | 사이드바 |
| launcher | ランチャー | 실행 항목 |
| lock | ロック | 잠금 |
| unlock | ロック解除 | 잠금 해제 |
| hold | 押し続ける | 누르고 있기 |
| loop | 繰り返し | 반복 |
| theme | テーマ | 테마 |
| display | ディスプレイ | 모니터 |
| settings | 設定 | 설정 |
| tray | 通知領域 | 트레이 |
| profile | プロファイル | 프로필 |
| gesture | ジェスチャー | 제스처 |
| tap | タップ | 탭 |
| long press | 長押し | 길게 누르기 |
| double tap | ダブルタップ | 두 번 탭 |
| macro | マクロ | 매크로 |
| step | ステップ | 단계 |
| widget | ウィジェット | 위젯 |
| plugin | プラグイン | 플러그인 |

## What stays as it is

- What is between backticks: the names of fields, tokens, files and actions.
- `Plinth`, `Windows`, `Stream Deck` and the names of the formats.
- **Performance Meter**, a widget: it is a name too.
- **Night Shift**, the template Plinth opens the first time: it is a name, as that of a game.
- What Windows or a program says of an error, which goes after ours in its own words.
- The word `Language` beside its translation in the settings, for whoever lands in a language they cannot read.
