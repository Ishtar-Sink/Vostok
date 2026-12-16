import type { AllSettings, CatalogSetting } from '../../shared/api';

const FILES = ['main', 'specs', 'tasks', 'documents', 'autonomy', 'reviews', 'models', 'memory', 'context', 'skills', 'sequences', 'loops'];

function shaOf(index: number): string {
  return 'a'.repeat(63) + (index < 10 ? String(index) : 'b');
}

function key(partial: Partial<CatalogSetting> & Pick<CatalogSetting, 'chave' | 'arquivo' | 'tipo' | 'rotulo' | 'categoria' | 'nivel' | 'subgrupo' | 'valor'>): CatalogSetting {
  return { ajuda: `Ajuda de ${partial.rotulo}`, estrutural: false, ...partial };
}

export const SETTINGS_FIXTURE: AllSettings = {
  arquivos: Object.fromEntries(FILES.map((name, index) => [`${name}.yml`, shaOf(index)])),
  chaves: [
    key({ chave: 'autonomy.max_decisions', arquivo: 'autonomy.yml', tipo: 'numero', rotulo: 'Limite de decisões', categoria: 'Condução', nivel: 'essencial', subgrupo: null, valor: 0 }),
    key({ chave: 'autonomy.evidence_review', arquivo: 'autonomy.yml', tipo: 'opcoes', rotulo: 'Quem confere as evidências', categoria: 'Condução', nivel: 'essencial', subgrupo: null, opcoes: ['usuario', 'coordenador'], valor: 'usuario' }),
    key({ chave: 'main.review.task', arquivo: 'main.yml', tipo: 'booleano', rotulo: 'Revisar a tarefa', categoria: 'Revisões', nivel: 'essencial', subgrupo: null, valor: true }),
    key({ chave: 'tasks.change_subsection', arquivo: 'tasks.yml', tipo: 'texto', rotulo: 'Subseção de mudanças', categoria: 'Pastas e formato', nivel: 'avancado', subgrupo: 'Tarefas', estrutural: true, aviso: 'Mudar isto quebra as tarefas existentes.', valor: 'Mudar' }),
    key({ chave: 'tasks.regression_alert', arquivo: 'tasks.yml', tipo: 'lista', rotulo: 'Palavras de alerta', categoria: 'Execução', nivel: 'essencial', subgrupo: null, valor: ['FAILED', 'error'] }),
    key({ chave: 'documents.embed_max_mb', arquivo: 'documents.yml', tipo: 'numero', rotulo: 'Tamanho máximo para embutir', categoria: 'Documentos finais', nivel: 'essencial', subgrupo: null, valor: 10 }),
    key({ chave: 'documents.brand.name', arquivo: 'documents.yml', tipo: 'texto', rotulo: 'Nome da marca', categoria: 'Documentos finais', nivel: 'essencial', subgrupo: null, skill: { nome: 'customize-documents', pedido: 'customize a marca dos documentos' }, valor: 'Vostok' }),
    key({ chave: 'documents.brand.primary', arquivo: 'documents.yml', tipo: 'cor', rotulo: 'Cor principal da marca', categoria: 'Documentos finais', nivel: 'essencial', subgrupo: null, valor: '' }),
    key({ chave: 'documents.font.display', arquivo: 'documents.yml', tipo: 'texto', rotulo: 'Fonte dos títulos', categoria: 'Documentos finais', nivel: 'avancado', subgrupo: 'Tema', valor: 'Outfit' }),
    key({ chave: 'specs.front_matter', arquivo: 'specs.yml', tipo: 'bloco', rotulo: 'Cabeçalho da spec', categoria: 'Pastas e formato', nivel: 'avancado', subgrupo: 'Specs', valor: 'id: SPEC\nstatus: draft' }),
    key({ chave: 'models.profiles', arquivo: 'models.yml', tipo: 'yaml', rotulo: 'Perfis de modelo', categoria: 'Agentes e modelos', nivel: 'avancado', subgrupo: 'Modelos', valor: 'padrao:\n  modelo: sonnet' }),
    key({ chave: 'memory.search_max_results', arquivo: 'memory.yml', tipo: 'numero', rotulo: 'Máximo de resultados da busca', categoria: 'Memória e contexto', nivel: 'essencial', subgrupo: null, valor: 5 }),
    key({
      chave: 'tasks.extra_do_usuario',
      arquivo: 'tasks.yml',
      tipo: 'yaml',
      rotulo: 'extra_do_usuario',
      ajuda: 'Chave fora do catálogo do harness: edite o texto YAML.',
      categoria: 'Pastas e formato', nivel: 'avancado', subgrupo: 'Tarefas',
      catalogo: false,
      valor: 'a: 1',
    }),
    key({ chave: 'main.panel_port', arquivo: 'main.yml', tipo: 'numero', rotulo: 'Porta do painel', categoria: 'Painel e projeto', nivel: 'essencial', subgrupo: null, valor: 4173 }),
    key({ chave: 'main.harness.tool', arquivo: 'main.yml', tipo: 'opcoes', rotulo: 'Ferramenta de IA', categoria: 'Painel e projeto', nivel: 'essencial', subgrupo: null, opcoes: ['claude', 'codex'], valor: 'claude' }),
    key({ chave: 'main.harness.repository', arquivo: 'main.yml', tipo: 'texto', rotulo: 'Repositório do harness', categoria: 'Painel e projeto', nivel: 'avancado', subgrupo: 'Harness', valor: 'x' }),
    key({ chave: 'sequences.specs', arquivo: 'sequences.yml', tipo: 'numero', rotulo: 'Próxima spec', categoria: 'Painel e projeto', nivel: 'avancado', subgrupo: 'Numeração', valor: 118 }),
    key({ chave: 'loops.limits.portao-repetido', arquivo: 'loops.yml', tipo: 'numero', rotulo: 'Portão repetido', categoria: 'Condução', nivel: 'avancado', subgrupo: 'Voltas', valor: 3 }),
    key({ chave: 'loops.brake_multiplier', arquivo: 'loops.yml', tipo: 'numero', rotulo: 'Multiplicador do freio', categoria: 'Condução', nivel: 'avancado', subgrupo: 'Voltas', valor: 2 }),
    key({ chave: 'autonomy.checks', arquivo: 'autonomy.yml', tipo: 'yaml', rotulo: 'Checagens das decisões', categoria: 'Condução', nivel: 'avancado', subgrupo: 'Aval', valor: 'a: 1' }),
    key({ chave: 'tasks.copy_evidence', arquivo: 'tasks.yml', tipo: 'booleano', rotulo: 'Cópia das evidências', categoria: 'Evidências', nivel: 'essencial', subgrupo: null, valor: true }),
    key({ chave: 'main.review_rounds.spec', arquivo: 'main.yml', tipo: 'numero', rotulo: 'Rodadas da revisão da spec', categoria: 'Revisões', nivel: 'essencial', subgrupo: null, valor: 1, ajuda: 'Rodadas da revisão sem contexto da spec, de 1 a 5.' }),
    key({ chave: 'main.review_rounds.plan', arquivo: 'main.yml', tipo: 'numero', rotulo: 'Rodadas da revisão do plano', categoria: 'Revisões', nivel: 'essencial', subgrupo: null, valor: 1, ajuda: 'Rodadas da revisão sem contexto do plano, de 1 a 5.' }),
    key({ chave: 'main.project_rounds.decompose', arquivo: 'main.yml', tipo: 'numero', rotulo: 'Rodadas da decomposição', categoria: 'Revisões', nivel: 'avancado', subgrupo: 'Rodadas das etapas do projeto', valor: 2, ajuda: 'Teto de rodadas da etapa no projeto.' }),
    key({ chave: 'documents.cutoff_hour', arquivo: 'documents.yml', tipo: 'texto', rotulo: 'Horário de corte', categoria: 'Documentos finais', nivel: 'essencial', subgrupo: null, valor: '18:00', ajuda: 'Hora em que o documento fecha o dia.' }),
  ],
  categorias: [
    { nome: 'Painel e projeto', ancora: 'painel', resumo: 'Porta, ferramenta de IA' },
    { nome: 'Agentes e modelos', ancora: 'agentes', resumo: 'Modelos, subagentes, turnos' },
    { nome: 'Revisões', ancora: 'revisoes', resumo: 'Liga e desliga, rodadas' },
    { nome: 'Condução', ancora: 'conducao', resumo: 'Aval, push, release' },
    { nome: 'Execução', ancora: 'execucao', resumo: 'Falhas, regressão, build' },
    { nome: 'Evidências', ancora: 'evidencias', resumo: 'Conferência, cópia' },
    { nome: 'Documentos finais', ancora: 'documentos', resumo: 'Marca, cores, mídia' },
    { nome: 'Memória e contexto', ancora: 'memoria', resumo: 'Contexto, busca' },
    { nome: 'Pastas e formato', ancora: 'formato', resumo: 'Pastas, IDs, status, seções' },
  ],
};
