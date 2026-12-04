import { ALL_SETTINGS_URL, useResource, type AllSettings } from '../../../shared/api';
import { PilotGroups } from './pilot-groups';
import { PilotSearch } from './pilot-search';
import { PilotShell } from './pilot-shell';
import { PilotTable } from './pilot-table';

export function PilotPage({ pilot }: { pilot: 1 | 2 | 3 }) {
  const resource = useResource<AllSettings>(ALL_SETTINGS_URL, 0);
  return (
    <PilotShell pilot={pilot} resource={resource}>
      {(data) => (pilot === 1 ? <PilotGroups data={data} /> : pilot === 2 ? <PilotSearch data={data} /> : <PilotTable data={data} />)}
    </PilotShell>
  );
}
