import { warnError } from './notices';

export async function act(button: HTMLButtonElement, work: () => unknown) {
  button.disabled = true;
  try {
    await work();
  } catch (error) {
    warnError(error);
  } finally {
    button.disabled = false;
  }
}
