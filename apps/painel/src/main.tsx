import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import './theme/tokens.css';
import './app.css';
import { useLiveVersion, useResource, type Brand, type Overview, type ProjectList } from './shared/api';
import { applyBrand } from './shared/brand';
import { useRoute } from './shared/router';
import { PainelShell } from './layout/painel-shell';
import { HomePage } from './features/home/home-page';
import { waitingItems } from './features/home/pending-queues';
import { ProjectsPage } from './features/projects/projects-page';
import { ProjectPage } from './features/project/project-page';
import { SpecsPage } from './features/specs/specs-page';
import { SpecPage } from './features/spec/spec-page';
import { TasksPage } from './features/board/tasks-page';
import { TaskPage } from './features/task/task-page';
import { DocumentsPage } from './features/documents/documents-page';
import { SettingsPage } from './features/settings/settings-page';
import { EmptyState } from './ui/empty-state/empty-state';
import { BackToTop } from './shared/back-to-top';

export type Theme = 'light' | 'dark';

function initialTheme(): Theme {
  try {
    const saved = localStorage.getItem('vostok-tema');
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {
    // Sem armazenamento: segue o sistema.
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function App() {
  const route = useRoute();
  const { version, connected } = useLiveVersion();
  const brand = useResource<Brand>('/api/marca', version);
  const overview = useResource<Overview>('/api/visao', version);
  const [theme, setTheme] = useState<Theme>(initialTheme);
  const projects = useResource<ProjectList>('/api/projetos', version);

  const data = overview.kind === 'ready' ? overview.data : null;
  const project = data?.project ?? '';
  const pending = data ? waitingItems(data.specs).length : 0;
  const brandData = brand.kind === 'ready' ? brand.data : null;

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem('vostok-tema', theme);
    } catch {
      // Preferência só desta sessão.
    }
  }, [theme]);

  useEffect(() => {
    if (brandData) applyBrand(brandData, project);
  }, [brandData, project]);

  return (
    <PainelShell
      name={brandData?.brand.name || project || 'Vostok'}
      icon={brandData?.icon_data ?? ''}
      repo={project || 'Vostok'}
      route={route}
      specs={data?.specs ?? []}
      projects={projects.kind === 'ready' ? projects.data.projects : []}
      pending={pending}
      theme={theme}
      onThemeChange={setTheme}
      connected={connected}
    >
      {route.page === 'dashboard' && <HomePage version={version} />}
      {route.page === 'projects' && <ProjectsPage version={version} />}
      {route.page === 'project' && <ProjectPage id={route.id} version={version} />}
      {route.page === 'specs' && <SpecsPage version={version} />}
      {route.page === 'spec' && <SpecPage id={route.id} view={route.view} version={version} />}
      {route.page === 'tasks' && <TasksPage version={version} />}
      {route.page === 'task' && <TaskPage spec={route.spec} task={route.task} version={version} />}
      {route.page === 'documents' && <DocumentsPage version={version} />}
      {route.page === 'settings' && <SettingsPage />}
      {route.page === 'missing' && <EmptyState title="Página não encontrada" description="Volte pelo menu da barra lateral." />}
      <BackToTop />
    </PainelShell>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
