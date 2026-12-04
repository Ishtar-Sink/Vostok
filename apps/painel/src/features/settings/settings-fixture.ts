import type { AllSettings, CatalogSetting } from '../../shared/api';

const FILES = ['main', 'specs', 'tasks', 'documents', 'autonomy', 'reviews', 'models', 'memory', 'context', 'skills', 'sequences'];

function shaOf(index: number): string {
  return 'a'.repeat(63) + (index < 10 ? String(index) : 'b');
}

function key(partial: Partial<CatalogSetting> & Pick<CatalogSetting, 'chave' | 'arquivo' | 'tipo' | 'rotulo' | 'grupo' | 'valor'>): CatalogSetting {
  return { ajuda: `Ajuda de ${partial.rotulo}`, estrutural: false, ...partial };
}

export const SETTINGS_FIXTURE: AllSettings = {
  arquivos: Object.fromEntries(FILES.map((name, index) => [`${name}.yml`, shaOf(index)])),
  chaves: [
    key({ chave: 'autonomy.max_decisions', arquivo: 'autonomy.yml', tipo: 'numero', rotulo: 'Limite de decisões', grupo: 'Autonomia', valor: 0 }),
    key({ chave: 'autonomy.evidence_review', arquivo: 'autonomy.yml', tipo: 'opcoes', rotulo: 'Quem confere as evidências', grupo: 'Autonomia', opcoes: ['usuario', 'coordenador'], valor: 'usuario' }),
    key({ chave: 'main.review.task', arquivo: 'main.yml', tipo: 'booleano', rotulo: 'Revisar a tarefa', grupo: 'Revisões', valor: true }),
    key({ chave: 'tasks.regression_alert', arquivo: 'tasks.yml', tipo: 'lista', rotulo: 'Palavras de alerta', grupo: 'Tarefas', valor: ['FAILED', 'error'] }),
    key({ chave: 'tasks.change_subsection', arquivo: 'tasks.yml', tipo: 'texto', rotulo: 'Subseção de mudanças', grupo: 'Tarefas', estrutural: true, aviso: 'Mudar isto quebra as tarefas existentes.', valor: 'Mudar' }),
    key({ chave: 'documents.brand.name', arquivo: 'documents.yml', tipo: 'texto', rotulo: 'Nome da marca', grupo: 'Documentos', skill: { nome: 'customize-documents', pedido: 'customize a marca dos documentos' }, valor: 'Vostok' }),
    key({ chave: 'specs.front_matter', arquivo: 'specs.yml', tipo: 'bloco', rotulo: 'Cabeçalho da spec', grupo: 'Specs', valor: 'id: SPEC\nstatus: draft' }),
    key({ chave: 'models.profiles', arquivo: 'models.yml', tipo: 'yaml', rotulo: 'Perfis de modelo', grupo: 'Modelos', valor: 'padrao:\n  modelo: sonnet' }),
    key({ chave: 'memory.search_max_results', arquivo: 'memory.yml', tipo: 'numero', rotulo: 'Máximo de resultados da busca', grupo: 'Memória', valor: 5 }),
    key({
      chave: 'tasks.extra_do_usuario',
      arquivo: 'tasks.yml',
      tipo: 'yaml',
      rotulo: 'extra_do_usuario',
      ajuda: 'Chave fora do catálogo do harness: edite o texto YAML.',
      grupo: 'Tarefas',
      valor: 'a: 1',
    }),
  ],
};
