import { call } from './ipc';
import {
  camelize,
  type ModrinthProject,
  type ModrinthVersion,
  type SearchRequest,
  type SearchResponse,
} from './types';

export async function searchModrinth(request: SearchRequest): Promise<SearchResponse> {
  const raw = await call<unknown>('modrinth_search', { request });
  return camelize<SearchResponse>(raw);
}

export async function getProject(id: string): Promise<ModrinthProject> {
  const raw = await call<unknown>('modrinth_project', { id });
  return camelize<ModrinthProject>(raw);
}

export async function getVersions(
  projectId: string,
  loader?: string | null,
  gameVersion?: string | null
): Promise<ModrinthVersion[]> {
  const raw = await call<unknown>('modrinth_versions', {
    projectId,
    loader: loader ?? null,
    gameVersion: gameVersion ?? null,
  });
  return camelize<ModrinthVersion[]>(raw);
}
