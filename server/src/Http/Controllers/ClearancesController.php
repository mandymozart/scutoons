<?php
declare(strict_types=1);

namespace Scutoons\Http\Controllers;

use Psr\Http\Message\ResponseInterface as Response;
use Psr\Http\Message\ServerRequestInterface as Request;
use Scutoons\Domain\Access\Clearances;
use Scutoons\Domain\Access\ToonGrants;
use Scutoons\Http\CurrentSession;
use Scutoons\Http\Json;

/**
 * Clearance (#1247) – signed in (a session, a paired deck or editor, a token):
 *   GET /api/me/clearances   { clearances: ["paid"], paid: bool }   the rules an admin switched on at the user;
 *   `paid` answers "may this member run paid driver services". The spore runner asks it before a paid spore runs.
 */
final class ClearancesController
{
    public function __construct(private readonly Clearances $clearances, private readonly ToonGrants $toonGrants)
    {
    }

    public function mine(Request $request, Response $response): Response
    {
        $user = CurrentSession::of($request)->requireUser();
        $id = (string) $user['id'];
        return Json::response($response, 200, [
            'status' => 'success',
            'clearances' => $this->clearances->of($id),
            'paid' => $this->clearances->allows($id, Clearances::PAID),
            'toon_scope' => $this->toonGrants->scope($id)->proof(),
        ], ['Cache-Control' => 'no-store']);
    }
}
