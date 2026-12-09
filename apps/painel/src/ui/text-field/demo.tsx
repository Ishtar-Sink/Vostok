import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import '../../theme/tokens.css';
import '../../app.css';
import { Autocomplete } from '../autocomplete/autocomplete';
import { SelectField } from '../select-field/select-field';
import { TextAreaField } from '../text-area-field/text-area-field';
import { TextField } from './text-field';

const params = new URLSearchParams(window.location.search);
document.documentElement.dataset.theme = params.get('tema') === 'escuro' ? 'dark' : 'light';

const PROJECTS = [
  { value: 'loja', label: 'Loja virtual' },
  { value: 'blog', label: 'Blog' },
  { value: 'app', label: 'Aplicativo' },
];

function Demo() {
  const [scope, setScope] = useState('todos');
  const [project, setProject] = useState<string | null>(null);
  return (
    <main style={{ padding: 'var(--s6)', display: 'grid', gap: 'var(--s4)', maxWidth: 480 }}>
      <TextField label="Nome do projeto" help="Aparece no menu" />
      <TextField label="E-mail" error="Informe um e-mail válido" />
      <SelectField
        label="Escopo"
        options={[
          { value: 'todos', label: 'Todos os projetos' },
          { value: 'loja', label: 'Loja virtual' },
        ]}
        value={scope}
        onChange={setScope}
      />
      <TextAreaField label="Motivo da recusa" counter="0 de 200 caracteres" autoResize />
      <Autocomplete label="Projeto" options={PROJECTS} value={project} onChange={setProject} />
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<Demo />);
