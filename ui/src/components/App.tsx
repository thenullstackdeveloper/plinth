import { Fragment, useCallback, useEffect, useRef, useState } from "react";

import {
  closeSettings,
  type Created,
  defaultTheme,
  languageSettings,
  listApplications,
  onLanguageChanged,
  onPanelChanged,
  onPluginStopped,
  onReadingsChanged,
  onSettingsCloseAsked,
  onTemplateError,
  onTemplateQuestion,
  type Reason,
  reasonOf,
  startupErrors,
  takePluginStops,
  templateQuestion,
  type ThemeVars,
} from "../adapters/panelApi";
import { useEditorStore } from "../store/editorStore";
import { usePanelStore } from "../store/panelStore";
import { subscription } from "../subscription";
import { languageOf, TextsProvider } from "../texts";
import { isUiLanguage, type UiLanguage } from "../texts/languages";
import { themeStyle } from "../theme";
import { ApplicationsView } from "./ApplicationsView";
import { ButtonsView } from "./editor/ButtonsView";
import { FolderQuestion } from "./editor/FolderDialog";
import { UnsavedQuestion } from "./editor/UnsavedDialog";
import { ErrorStrip, type ErrorStripProps } from "./ErrorStrip";
import { ImportView } from "./ImportView";
import { LibraryView } from "./library/LibraryView";
import { CreatedNote } from "./library/NewTemplateDialog";
import { Panel } from "./Panel";
import { PluginsView } from "./plugins/PluginsView";
import { type SettingsSection, SettingsMenu } from "./SettingsMenu";
import { SettingsView } from "./SettingsView";
import { TemplateErrorCard } from "./TemplateErrorCard";
import { ReasonText } from "./ReasonText";
import { TemplatePicker } from "./TemplatePicker";
import { useWindowFitsContent } from "./useWindowFitsContent";

/**
 * The settings window loads the same page on `#settings`, and the import
 * window on `#import`; the panel window loads it with no hash. Each view has
 * its own hooks.
 */
export function App() {
  return (
    <TextsProvider language={useLanguage()}>
      <Page />
    </TextsProvider>
  );
}

/**
 * The language Rust opened the window in, and then the one it says it speaks. It is kept in the
 * address, so a page that is loaded again starts in it.
 */
function useLanguage(): UiLanguage {
  const [language, setLanguage] = useState(() => languageOf(window.location.search));
  useEffect(() => {
    let told = false;
    const take = (tag: string) => {
      if (!isUiLanguage(tag)) return;
      document.documentElement.lang = tag;
      window.history.replaceState(null, "", `?lang=${tag}${window.location.hash}`);
      setLanguage(tag);
    };
    const listening = onLanguageChanged((tag) => {
      told = true;
      take(tag);
    });
    // It may have changed while the window opened, before it was listening.
    void listening.then(languageSettings).then(
      ({ chosen, system }) => {
        if (!told) take(chosen ?? system);
      },
      () => {},
    );
    return subscription(listening);
  }, []);
  return language;
}

function Page() {
  switch (window.location.hash) {
    case "#settings":
      return <SettingsApp />;
    case "#import":
      return <ImportApp />;
    default:
      return <PanelApp />;
  }
}

/**
 * Plinth's `default` theme, asked for once: the settings and import windows
 * are Plinth's, not the template's, so they never take its theme, which rules
 * only inside the panel; and a panel whose first load failed has none yet.
 * Without it they still work, on the browser's
 * colours.
 */
function useDefaultTheme(): ThemeVars {
  const [theme, setTheme] = useState<ThemeVars>({});

  useEffect(() => {
    defaultTheme().then(setTheme, () => {});
  }, []);

  return theme;
}

/**
 * The settings window, on the default theme: at its head the template, which
 * the panel shows; on the left the menu of its sections, the applications only
 * where the system says which one is in front; the section chosen; and at its foot,
 * always in view, what there is to know of the template just made, whatever the
 * section, and why the last change was refused, until another choice is picked.
 */
export function SettingsApp() {
  const theme = useDefaultTheme();
  const [errors, setErrors] = useState<Reason[]>([]);
  const [made, setMade] = useState<{ created: Created; asked: string } | null>(null);
  /** Why something was not done, or nothing as another is asked for; what was said of the one before goes. */
  const tell = useCallback((reason: Reason | Reason[] | null) => {
    setMade(null);
    setErrors(reason === null ? [] : [reason].flat());
  }, []);
  const [section, setSection] = useState<SettingsSection>("panel");
  const [hasApplications, setHasApplications] = useState(false);
  const main = useRef<HTMLElement>(null);
  useWindowFitsContent(main);
  // Without an answer there are none to list.
  useEffect(() => {
    listApplications().then(({ supported }) => setHasApplications(supported), () => {});
  }, []);
  // What would lose the changes of the buttons asks first, whatever the section.
  useEffect(
    () =>
      subscription(
        onSettingsCloseAsked((then) => {
          useEditorStore.getState().leave((now) => {
            const next = then.kind === "template" ? { ...then, key: now(then.key) } : then;
            void closeSettings(next).catch((e) => tell(reasonOf(e)));
          });
        }),
      ),
    [tell],
  );
  // What was pressed to come here may have gone with the section it was in: the focus goes to where this one is chosen.
  const wasSection = useRef(section);
  useEffect(() => {
    const isAnother = wasSection.current !== section;
    wasSection.current = section;
    if (!isAnother || document.activeElement !== document.body) return;
    main.current?.querySelector<HTMLElement>('.settings-window__menu [aria-current="page"]')?.focus();
  }, [section]);
  const pick = (next: SettingsSection) => {
    tell(null);
    setSection(next);
  };
  /** The one that is on the panel opens in the buttons. */
  const goToNew = (created: Created, asked: string) => {
    if (created.put === "put") pick("buttons");
    setErrors(created.why === null ? [] : [created.why]);
    setMade({ created, asked });
  };
  return (
    <main className="settings-window" ref={main} style={themeStyle(theme)}>
      <TemplatePicker onError={tell} />
      <div className="settings-window__sections">
        <SettingsMenu section={section} without={hasApplications ? [] : ["applications"]} onPick={pick} />
        <div className="settings-window__section">
          {section === "panel" && <SettingsView onError={tell} />}
          {section === "library" && <LibraryView onError={tell} onEdit={() => pick("buttons")} onCreated={goToNew} />}
          {section === "buttons" && <ButtonsView />}
          {section === "applications" && <ApplicationsView onError={tell} />}
          {section === "plugins" && <PluginsView onError={tell} />}
        </div>
      </div>
      <UnsavedQuestion />
      <FolderQuestion />
      {/* Always there: a screen reader says what comes to it, and not one that comes with it. */}
      <p className="settings-window__made" role="status">
        {made !== null && <CreatedNote {...made} />}
      </p>
      {errors.length > 0 && (
        <p className="settings-window__foot" role="alert">
          {/* One under another: the line breaks are kept. */}
          {errors.map((error, i) => (
            <Fragment key={i}>
              {i > 0 && "\n"}
              <ReasonText reason={error} />
            </Fragment>
          ))}
        </p>
      )}
    </main>
  );
}

/** The window of a Stream Deck profile being imported, on the default theme. */
function ImportApp() {
  const theme = useDefaultTheme();
  return (
    <main className="settings" style={themeStyle(theme)}>
      <ImportView />
    </main>
  );
}

/** The error strip when there is no view, so no panel to float over and no theme but the default. */
function ErrorWithoutPanel(props: ErrorStripProps) {
  const theme = useDefaultTheme();
  return (
    <div style={themeStyle(theme)}>
      <ErrorStrip {...props} />
    </div>
  );
}

function PanelApp() {
  const error = usePanelStore((s) => s.error);
  const load = usePanelStore((s) => s.load);
  const refresh = usePanelStore((s) => s.refresh);
  const retell = usePanelStore((s) => s.retell);
  const dismissError = usePanelStore((s) => s.dismissError);
  const showPluginStopped = usePanelStore((s) => s.showPluginStopped);
  const hasView = usePanelStore((s) => s.view !== null);
  const theme = usePanelStore((s) => s.view?.theme);
  const templateError = usePanelStore((s) => s.templateErrors[0]);
  const queueTemplateErrors = usePanelStore((s) => s.queueTemplateErrors);
  const showTemplateError = usePanelStore((s) => s.showTemplateError);
  const dismissTemplateError = usePanelStore((s) => s.dismissTemplateError);
  const showQuestion = usePanelStore((s) => s.showQuestion);

  useEffect(() => {
    void load();
  }, [load]);

  // Say which widget Plinth has turned off, and why. Rust keeps it until the panel asks, and gives it once.
  const hearStops = useCallback(() => {
    takePluginStops()
      .then((stops) => stops.forEach(showPluginStopped))
      .catch(() => {});
  }, [showPluginStopped]);

  // Redraw when Rust changes the panel on its own (a template picked in the
  // tray). In another language it is the same panel, and a notice on it stays.
  // It may be back on this computer, and what stopped meanwhile waited for it.
  useEffect(
    () =>
      subscription(
        onPanelChanged((onlyLanguage) => {
          void (onlyLanguage ? retell() : load());
          hearStops();
        }),
      ),
    [load, retell, hearStops],
  );

  // Redraw when a value a button shows changes (a clock that turns a
  // minute), without asking for the images again.
  useEffect(() => subscription(onReadingsChanged(() => void refresh())), [refresh]);

  // One that stops now, and one that did before this was listening: not before it is, or what stops
  // in between would be told to nobody.
  useEffect(() => {
    const listening = onPluginStopped(hearStops);
    void listening.then(hearStops);
    return subscription(listening);
  }, [hearStops]);

  // Show why a template picked in the tray did not load. The panel keeps its
  // template, so nothing is asked again.
  useEffect(() => subscription(onTemplateError(showTemplateError)), [showTemplateError]);

  // Ask what Rust has to ask, also one from before the panel was listening:
  // that one gives way to whatever has come since.
  useEffect(() => {
    let told = false;
    const stop = subscription(
      onTemplateQuestion((question) => {
        told = true;
        showQuestion(question);
      }),
    );
    templateQuestion().then(
      (question) => {
        if (!told) showQuestion(question);
      },
      () => {},
    );
    return stop;
  }, [showQuestion]);

  // Show what did not load when Plinth started, the last template or
  // `launchers.json`: nothing could tell the panel then. Without an answer,
  // nothing is shown.
  useEffect(() => {
    startupErrors().then(queueTemplateErrors, () => {});
  }, [queueTemplateErrors]);

  return (
    <main>
      <Panel />
      {error !== null && !hasView && <ErrorWithoutPanel error={error} onDismiss={dismissError} />}
      {templateError !== undefined && (
        <div className="template-error-layer" style={themeStyle(theme ?? {})}>
          <TemplateErrorCard error={templateError} onClose={dismissTemplateError} />
        </div>
      )}
    </main>
  );
}
